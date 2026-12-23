/* The connection breaks, or nobody's there: what Ithmo says meanwhile, which keys there are, and
   that it goes on by itself. (What breaks is the relay between the two computers.) */
import { renameSync } from 'node:fs'
import { until } from '../lib/wait.mjs'
import { arrived, coming, list, MB, moving, nothingLeft, offer, picks } from './common.mjs'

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

  await check('Nobody’s there: it says so, files can wait on the list, and it’s all back by itself', async () => {
    const none = 'No computer to send to'
    line.cut()
    await until('it says so', async () => (await page.on(none)) && page.says(`${studio.name} looks asleep or off.`), 60_000)
    await picks(t, { name: 'Add files', place: none }, false)
    await picks(t, { name: 'Add folder', place: none }, true)
    await list(t, files.file('for later.txt'))
    await page.greyed({ name: 'Send', place: '1 item' }, 'nobody can take it')
    line.heal()
    await until('Send lights up once the other computer is back', async () => (await page.find({ name: `Send to ${studio.name}`, place: '1 item' })).off === false, 60_000)
  })
  await afterwards()
  await check('The other computer goes to sleep: it says so, until it wakes', async () => {
    await studio.order('sleep')
    await until('it says so', async () => (await page.on('No computer to send to')) && page.says(`${studio.name} looks asleep or off.`), 60_000)
    await studio.order('wake')
    await until('it’s the Send screen again', () => page.on(`Send to ${studio.name}`), 60_000)
  })
  await afterwards()

  await check('What was offered is gone when it should begin: it says what, waits, and goes on once it’s back', async () => {
    const path = files.file('moved away.txt', 4000)
    const elsewhere = `${path} (elsewhere)`
    const { id } = await offer(t, studio, path)
    renameSync(path, elsewhere)
    await studio.order('accept')
    const on = `Sending to ${studio.name}`
    await until('it says which file', async () => (await page.on(on)) && page.says(/“moved away\.txt” isn’t on this (PC|Mac|computer) any more\./), 15_000)
    await page.press({ name: 'Cancel', place: on }, 'it asks first', () => page.has({ name: 'Keep it', place: on }))
    await page.press({ name: 'Keep it', place: on }, 'it waits on', () => page.has({ name: 'Send again', place: on }))
    await page.press({ name: 'Send again', place: on }, 'it looks once more, and says that it still isn’t there', () => page.says('still isn’t there'))
    renameSync(elsewhere, path)
    await arrived(studio, id, [path])
    await until('it says Sent', () => page.on('Sent'))
  })
  await afterwards()
}
