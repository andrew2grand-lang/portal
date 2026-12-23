/* The connection breaks, nobody's there, or Ithmo itself crashes: what it says then, which keys
   there are, and that it goes on by itself. (What breaks is the relay between the two computers.) */
import { renameSync } from 'node:fs'
import { sleep, until } from '../lib/wait.mjs'
import { arrived, coming, list, MB, moving, nothingLeft, offer, picks } from './common.mjs'
import { roomy } from './window.mjs'

export async function away(t) {
  const { page, check, studio, files } = t
  const { line } = studio
  const phase = async () => (await t.transfer(studio))?.phase
  const connected = () => until('they’re connected again', async () => (await t.peer(studio)).online, 60_000)
  const afterwards = async () => {
    line.rate = Infinity
    line.heal()
    await connected()
    await t.home()
  }

  const long = files.file('long concert.mov', 60 * MB)
  for (const [doing, way, stop, begin, all, theirs] of [
    [
      'sending',
      `Sending to ${studio.name}`,
      'Stop sending',
      () => moving(t, studio, long),
      async (id) => {
        await arrived(studio, id, [long])
        await until('it says Sent', () => page.on('Sent'))
      },
      studio.receive,
    ],
    ['receiving', `Receiving from ${studio.name}`, 'Stop receiving', () => coming(t, studio, long), () => until('it all arrives', () => page.on('Received'), 60_000), t.received],
  ]) {
    const paused = `${way}: paused`
    const breaks = async () => {
      const id = await begin()
      line.cut()
      await until('it says that it’s paused', () => page.on(paused), 20_000)
      await page.press({ name: 'Cancel', place: paused }, 'it asks first', () => page.has({ name: 'Keep waiting', place: paused }))
      return id
    }
    await check(`The connection breaks while ${doing}: it waits, and goes on by itself`, async () => {
      const id = await breaks()
      await page.press({ name: 'Keep waiting', place: paused }, 'it waits on', async () => (await page.has({ name: 'Cancel', place: paused })) && (await phase()) === 'paused')
      line.rate = Infinity
      line.heal()
      await all(id)
    })
    await afterwards()
    await check(`The connection breaks while ${doing}: ${stop}`, async () => {
      await breaks()
      await page.press({ name: stop, place: paused }, 'it’s cancelled', () => page.on('Cancelled'))
      studio.now()
      line.heal()
      await studio.event('transfer', (x) => x.phase === 'cancelled' || x.gone, 60_000)
      await until('nothing of it is left', () => nothingLeft(theirs))
    })
    await afterwards()
  }

  const nobody = () => check('Nobody’s there: it says so, files can wait on the list, and it’s all back by itself', async () => {
    const none = 'No computer to send to'
    line.cut()
    await until('it says so', async () => (await page.on(none)) && page.says(`${studio.name} looks asleep or off.`), 60_000)
    // (Recent is there as ever)
    await page.press({ name: 'See all', place: none }, 'History opens', () => page.on('History'))
    await page.press({ name: 'Close', place: 'History' }, 'it closes', () => page.on(none))
    const rows = async () => (await page.keys()).filter((k) => /^Remove .+ from Recent$/.test(k.name)).length
    const before = await rows()
    await page.press({ name: /^Remove .+ from Recent$/, place: none, nth: 0 }, 'this row is gone', async () => (await rows()) === before - 1)
    await picks(t, { name: 'Add files', place: none }, false)
    await picks(t, { name: 'Add folder', place: none }, true)
    await list(t, files.file('for later.txt'))
    await page.greyed({ name: 'Send', place: '1 item' }, 'nobody can take it')
    line.heal()
    await until('Send lights up once the other computer is back', async () => (await page.find({ name: `Send to ${studio.name}`, place: '1 item' })).off === false, 60_000)
  })
  await roomy(t, nobody)
  await afterwards()
  await check('The other computer goes to sleep: it says so, until it wakes', async () => {
    await studio.order('sleep')
    await until('it says so', async () => (await page.on('No computer to send to')) && page.says(`${studio.name} looks asleep or off.`), 60_000)
    await studio.order('wake')
    await until('it’s the Send screen again', () => page.on(`Send to ${studio.name}`), 60_000)
  })
  await afterwards()

  await check('Send again, and the other computer is away by then: it says so; OK', async () => {
    const none = 'No computer to send to'
    const by = `Cancelled by ${studio.name}`
    await moving(t, studio, long)
    await studio.order('cancel')
    await until('it says by whom', () => page.on(by))
    studio.now()
    await page.press({ name: 'Send again', place: by }, 'the other computer is asked once more', async () => (await page.on(`Waiting for ${studio.name} to accept`)) && studio.event('transfer', (x) => x.direction === 'in' && x.phase === 'offered', 5000))
    await studio.order('accept')
    await until('it’s on its way', async () => (await page.on(`Sending to ${studio.name}`)) && (await phase()) === 'running', 15_000)
    await studio.order('cancel')
    await until('it says by whom', () => page.on(by))
    await studio.order('sleep')
    await until('Ithmo knows that nobody’s there', async () => !(await t.peer(studio)).online, 60_000)
    await page.press({ name: 'Send again', place: by }, 'it says why it can’t', () => page.says(`${studio.name} isn’t connected right now.`))
    await page.press({ name: 'OK', place: none }, 'the words are gone', async () => !(await page.says('isn’t connected right now')) && !(await page.has({ name: 'OK' })))
  })
  await studio.order('wake')
  await afterwards()

  const path = files.file('moved away.txt', 4000)
  const elsewhere = `${path} (elsewhere)`
  const on = `Sending to ${studio.name}`
  const again = { name: 'Send again', place: on }
  let id
  const waits = await check('What was offered is gone when it should begin: it says what, and waits', async () => {
    ;({ id } = await offer(t, studio, path))
    renameSync(path, elsewhere)
    await studio.order('accept')
    await until('it says which file', async () => (await page.on(on)) && page.says(/“moved away\.txt” isn’t on this (PC|Mac|computer) any more\./), 15_000)
    await page.press({ name: 'Cancel', place: on }, 'it asks first', () => page.has({ name: 'Keep it', place: on }))
    await page.press({ name: 'Keep it', place: on }, 'it waits on', () => page.has(again))
  })
  if (waits) {
    await check('What was offered is gone, and Send again is pressed: it says that it still isn’t there', () => page.press(again, 'it looks once more, and says that it still isn’t there', () => page.says('still isn’t there')))
    await check('What was offered is back: it goes on', async () => {
      renameSync(elsewhere, path)
      await arrived(studio, id, [path])
      await until('it says Sent', () => page.on('Sent'))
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
        await page.press({ name: 'Cancel', place: way }, 'it asks first', () => page.has({ name: 'Keep it', place: way }))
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
