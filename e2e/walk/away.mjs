/* The connection breaks, nobody's there, or Ithmo itself crashes: what it says then, which keys
   there are, and that it goes on by itself. (What breaks is the relay between the two computers.)
   A transfer stays on its own screen through all of it: only the line under the title, the numbers
   and the keys change (§2.8). */
import { renameSync } from 'node:fs'
import { join } from 'node:path'
import { same } from '../lib/files.mjs'
import { sleep, until } from '../lib/wait.mjs'
import { arrived, cancels, closesNote, coming, incoming, list, listOf, MB, moving, offer, picks, waits } from './common.mjs'
import { roomy } from './window.mjs'

const LOST = 'Connection lost. Reconnecting…'

export async function away(t) {
  const { page, check, studio, files } = t
  const { line } = studio
  const phase = async () => (await t.transfer(studio))?.phase
  const shown = async () => (await t.transfer(studio))?.shown
  const connected = () => until('they’re connected again', async () => (await t.peer(studio)).online, 60_000)
  const afterwards = async () => {
    line.rate = Infinity
    line.heal()
    await connected()
    await t.home()
  }

  const long = files.file('long concert.mov', 60 * MB)
  const comes = () => until('it all arrives', () => page.on('Received'), 60_000)
  const goes = async (id) => {
    await arrived(studio, id, [long])
    await until('it says Sent', () => page.on('Sent'))
  }
  for (const [doing, way, out, begin, all] of [
    ['sending', `Sending to ${studio.name}`, true, () => moving(t, studio, long), goes],
    ['receiving', `Receiving from ${studio.name}`, false, () => coming(t, studio, long), comes],
  ]) {
    const [stop, keep] = out ? ['Stop sending', 'Keep sending'] : ['Stop receiving', 'Keep receiving']
    /** The same screen, with this line under its title */
    const says = (words) => async () => (await page.on(way)) && page.says(words)
    const breaks = async () => {
      const id = await begin()
      line.cut()
      await until(`it says “${LOST}”`, says(LOST), 20_000)
      return id
    }
    await check(`The connection breaks while ${doing}: a line says so, and it goes on by itself`, async () => {
      const id = await breaks()
      await cancels(t, studio, way, out)
      await page.press({ name: keep, place: way }, 'it goes on looking', async () => (await page.has({ name: 'Cancel', place: way })) && (await shown()) === 'reconnecting')
      line.rate = Infinity
      line.heal()
      await all(id)
    })
    await afterwards()
    await check(`The connection breaks while ${doing}, and Pause is pressed: once it’s back it’s still paused, until Resume`, async () => {
      const id = await breaks()
      await page.press({ name: 'Pause', place: way }, 'it’s paused, connection or not', async () => (await page.on('Paused')) && (await shown()) === 'paused_here')
      line.heal()
      await connected()
      const { bytes } = await t.transfer(studio)
      await sleep(3000)
      if (!(await page.on('Paused')) || (await t.transfer(studio)).bytes !== bytes) throw new Error('it went on without anybody')
      await page.press({ name: 'Resume', place: 'Paused' }, 'it goes on', async () => (await page.on(way)) && (await t.transfer(studio)).bytes > bytes, { ms: 20_000 })
      line.rate = Infinity
      await all(id)
    })
    await afterwards()
    await check(`The connection breaks while ${doing}: ${stop}, and once it’s back nothing is kept there either`, async () => {
      await breaks()
      await cancels(t, studio, way, out)
      await page.press({ name: stop, place: way }, 'it’s cancelled', () => page.on('Cancelled'))
      studio.now()
      line.heal()
      await studio.event('transfer', (x) => x.phase === 'cancelled' || x.gone, 60_000)
      await until('nothing of it is kept', () => studio.nothingKept())
    })
    await afterwards()

    // Mission 12 §5: ten seconds, where it was a minute; and a key, because he asked for it
    await check(`The connection breaks while ${doing}, and ten seconds later it’s at rest: it can’t be reached, and it carries on by itself. Try again now tries at once`, async () => {
      const id = await breaks()
      const rests = says(`${studio.name} can’t be reached. It carries on by itself when it’s back.`)
      await until('it says so', rests, 20_000)
      await page.press({ name: 'Try again now', place: way }, 'it says that it tries', says(`Trying to reach ${studio.name}…`), { ms: 2000 })
      await until('nobody was there: at rest again', rests, 20_000)
      // (pressed first, and then the line is back: Ithmo also tries by itself every second, and on a fast computer all
      // of it is there 0.2 s later. The press would get whatever stands on the next screen, "Done" on a Mac.)
      await page.press({ name: 'Try again now', place: way }, 'it says that it tries', says(`Trying to reach ${studio.name}…`), { ms: 2000 })
      line.heal()
      await until('it goes on', async () => (await page.on(out ? 'Sent' : 'Received')) || (await shown()) === 'moving' || (await phase()) === 'running', 10_000)
      line.rate = Infinity
      await all(id)
    })
    await afterwards()
    if (!out) continue

    await check('The other computer goes to sleep in the middle: it says so, and it carries on once it’s awake', async () => {
      const id = await begin()
      await studio.order('sleep')
      await until('it says so', says(`${studio.name} is asleep. It carries on by itself when it’s back.`), 20_000)
      await studio.order('wake')
      await until('it goes on by itself', async () => (await page.on(way)) && (await shown()) === 'moving', 60_000)
      line.rate = Infinity
      await all(id)
    })
    await afterwards()
  }

  const from = `Receiving from ${studio.name}`
  await check('It answers, but nothing moves: Waiting for it. Then Ithmo is closed there, and opened again: it carries on', async () => {
    // (it sends the first piece, and takes a quarter of an hour over the next)
    await studio.anew('--rate', '1000')
    await connected()
    await t.home()
    await incoming(t, studio, long)
    await page.press({ name: 'Accept' }, 'they start to arrive', async () => (await page.on(from)) && (await t.transfer(studio)).bytes > 0, { ms: 15_000 })
    await until('it says that it waits', async () => (await page.on(from)) && page.says(`Waiting for ${studio.name}…`), 20_000)
    await studio.quit()
    await until('it says that it’s closed there', async () => (await page.on(from)) && page.says('Ithmo is closed there. It carries on by itself when it’s back.'), 20_000)
    await studio.anew()
    await comes()
  })
  await studio.anew() // (as it was, however far that came)
  await afterwards()
  await check('What’s offered from there is gone when it should begin: somebody has to look there, and it comes once it’s back', async () => {
    const theirs = files.file('theirs.txt', 4000)
    await incoming(t, studio, theirs)
    renameSync(theirs, `${theirs} (elsewhere)`)
    await page.press({ name: 'Accept' }, 'it waits for the other computer', async () => (await page.on(from)) && page.says(`Waiting for ${studio.name}: somebody has to look at it there.`), { ms: 20_000 })
    renameSync(`${theirs} (elsewhere)`, theirs)
    await comes()
    const { savedTo } = (await t.transfer(studio)).result
    if (!same(theirs, join(savedTo, 'theirs.txt'))) throw new Error(`it isn’t the same in ${savedTo}`)
  })
  await afterwards()

  const nobody = () => check('Nobody’s there: it says so, files can wait on the list, and it’s all back by itself', async () => {
    const none = 'No computer to send to'
    line.cut()
    // Mission 12 §12: only what's known. It didn't say goodbye, so nobody can say that it's asleep
    await until('it says so', async () => (await page.on(none)) && page.says(`${studio.name} wasn’t found. It may be off, asleep or on another Wi-Fi.`), 60_000)
    // (Recent is there as ever)
    await page.press({ name: 'See all', place: none }, 'History opens', () => page.on('History'))
    await page.press({ name: 'Close', place: 'History' }, 'it closes', () => page.on(none))
    const rows = async () => (await page.keys()).filter((k) => /^Remove .+ from Recent$/.test(k.name)).length
    const before = await rows()
    await page.press({ name: /^Remove .+ from Recent$/, place: none, nth: 0 }, 'this row is gone', async () => (await rows()) === before - 1)
    await picks(t, { name: 'Add files', place: none }, false)
    await picks(t, { name: 'Add folder', place: none }, true)
    await list(t, files.file('for later.txt'))
    await page.greyed({ name: 'Send', place: listOf(1) }, 'nobody can take it')
    line.heal()
    await until('Send lights up once the other computer is back', async () => (await page.find({ name: `Send to ${studio.name}`, place: listOf(1) })).off === false, 60_000)
  })
  await roomy(t, nobody)
  await afterwards()
  await check('The other computer goes to sleep: it says so, until it wakes', async () => {
    await studio.order('sleep')
    await until('it says so', async () => (await page.on('No computer to send to')) && page.says(`${studio.name} is asleep. Wake it, and it connects by itself.`), 60_000)
    await studio.order('wake')
    await until('it’s the Send screen again', () => page.on(`Send to ${studio.name}`), 60_000)
  })
  await afterwards()
  await check('Ithmo is quit on the other computer: it says that it’s closed there, until it’s open again', async () => {
    await studio.quit()
    await until('it says so', async () => (await page.on('No computer to send to')) && page.says(`Ithmo is closed on ${studio.name}. Open it there, and it connects by itself.`), 60_000)
    await studio.anew()
    await until('it’s the Send screen again', () => page.on(`Send to ${studio.name}`), 60_000)
  })
  await afterwards()

  await check('Send again, and the other computer is away by then: a note says so, with a key to add the files again', async () => {
    const not = 'It wasn’t sent again'
    const by = `Cancelled by ${studio.name}`
    await moving(t, studio, long)
    await studio.order('cancel')
    await until('it says by whom', () => page.on(by))
    studio.now()
    let again
    await page.press({ name: 'Send again', place: by }, 'the other computer is asked once more', async () => {
      again ??= await studio.event('transfer', (x) => x.direction === 'in' && x.phase === 'offered', 5000)
      return (await page.on(`Sending to ${studio.name}`)) && waits(t, studio)
    })
    await studio.order('accept')
    await until('it’s on its way', async () => (await page.on(`Sending to ${studio.name}`)) && (await phase()) === 'running', 15_000)
    await studio.order('cancel')
    await until('it says by whom', () => page.on(by))
    await studio.order('sleep')
    await until('Ithmo knows that nobody’s there', async () => !(await t.peer(studio)).online, 60_000)
    await page.press({ name: 'Send again', place: by }, 'a note says that it wasn’t sent, and what to do', () => page.notes(not, `${studio.name} isn’t connected right now. Add the files again when it’s back.`))
    if (t.system.picker) await picks(t, { name: 'Add files', place: `Note “${not}”` }, false)
    else await closesNote(t)
  })
  await studio.order('wake')
  await afterwards()

  const path = files.file('moved away.txt', 4000)
  const elsewhere = `${path} (elsewhere)`
  const on = `Sending to ${studio.name}`
  const again = { name: 'Send again', place: on }
  let id
  const stays = await check('What was offered is gone when it should begin: it says what, and waits', async () => {
    ;({ id } = await offer(t, studio, path))
    renameSync(path, elsewhere)
    await studio.order('accept')
    await until('it says which file', async () => (await page.on(on)) && page.says(/“moved away\.txt” isn’t on this (PC|Mac|computer) any more\./), 15_000)
    await cancels(t, studio, on)
    await page.press({ name: 'Keep it', place: on }, 'it waits on', () => page.has(again))
  })
  if (stays) {
    await check('What was offered is gone, and Send again is pressed: a note says that it still isn’t there, and Try again looks once more', async () => {
      const [title, line] = ['The transfer can’t go on yet', '“moved away.txt” still isn’t there.']
      await page.press(again, 'it looks once more, and says that it still isn’t there', () => page.notes(title, line))
      await page.press({ name: 'Try again', place: `Note “${title}”` }, 'it looks once more, and says that it still isn’t there', async () => (await page.asked('portal_continue')).length === 1 && page.notes(title, line))
    })
    await check('What was offered is back: it goes on', async () => {
      renameSync(elsewhere, path)
      await arrived(studio, id, [path])
      await until('it says Sent', () => page.on('Sent'))
    })
    await check('What was offered went on by itself: the note that it can’t go on yet goes, too', async () => {
      const note = await page.note()
      if (!note) return
      await closesNote(t)
      throw new Error(`it’s all sent, and the note still says “${note.title}”: ${note.line}`)
    })
  }
  await afterwards()
}

/** Ithmo ends in the middle of a transfer (a crash, End task, the power). Started again, it goes on
    by itself; when that happens twice at the same place, it asks before the third time. */
export async function crashing(t) {
  const { page, check, studio, files } = t
  const long = files.file('long evening.mov', 60 * MB)
  for (const [doing, way, begin, all] of [
    ['sending', `Sending to ${studio.name}`, () => moving(t, studio, long), (id) => arrived(studio, id, [long])],
    ['receiving', `Receiving from ${studio.name}`, () => coming(t, studio, long), () => until('it all arrives', () => page.on('Received'), 60_000)],
  ]) {
    const goesOn = (after) =>
      until('it goes on', async () => {
        const now = await t.transfer(studio)
        return now?.phase === 'running' && now.bytes > after && page.on(way)
      }, 60_000)
    let id
    const once = await check(`Ithmo crashes while ${doing}: started again, it goes on by itself`, async () => {
      id = await begin()
      await sleep(1500)
      const { bytes } = await t.transfer(studio)
      await t.crash()
      await goesOn(bytes)
    })
    if (once)
      await check(`It crashes once more at the same place while ${doing}: now it asks first; Resume`, async () => {
        await t.crash()
        await until('it says why it waits', async () => (await page.on(way)) && page.says('Ithmo closed unexpectedly twice at this point, so it waits for you.'), 30_000)
        await cancels(t, studio, way, doing === 'sending')
        await page.press({ name: 'Keep it', place: way }, 'it waits on', () => page.has({ name: 'Resume', place: way }))
        const { bytes } = await t.transfer(studio)
        studio.now()
        await page.press({ name: 'Resume', place: way }, 'it goes on', () => goesOn(bytes), { ms: 60_000 })
        studio.line.rate = Infinity
        await all(id)
      })
    studio.line.rate = Infinity
    await until('they’re connected again', async () => (await t.peer(studio)).online, 60_000)
    await t.home()
  }
}
