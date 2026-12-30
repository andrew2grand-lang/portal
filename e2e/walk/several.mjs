/* A second other computer, Attic: what goes wrong while pairing, pairing asked for from there, more
   than one computer to send to, several transfers at a time, and the end of a pairing.

   A computer takes three requests to pair in ten minutes, and none for a minute after Ignore or
   Cancel; ten wrong codes in all lock pairing (Mission 04 §2). So Somebody asks three times right
   at the start and types eight wrong ones, and Attic's three come ten minutes later, spread over
   the walk, with other parts between them. */
import { join } from 'node:path'
import { sleep, until } from '../lib/wait.mjs'
import { arrived, list, MB, moving, nothingKept, picks, SHOW, shows, SLOW, stops, waits } from './common.mjs'
import { over } from './popup.mjs'
import { closeWindow } from './window.mjs'

const ADD = 'Pair another computer'
/** (No others: one is paired) */
const NONE = /^No (other )?computers found$/

/** The list of computers nearby, from Settings; `looking`: also while it says that there are none */
async function nearby(t) {
  const { page } = t
  await t.settings('Devices')
  await page.tidy(await page.find({ name: ADD, place: 'Settings, Devices' }))
  await until('it looks for more', () => page.on(/^(Pair another computer|No (other )?computers found)$/))
}
const lookAgain = async (t) => {
  if (NONE.test(await t.page.heading())) await t.page.press({ name: 'Look again', place: NONE }, 'it looks once more', () => t.page.on(ADD))
}

/** On a real network computers find each other by themselves; this one doesn't call out, so
    Ithmo looks for it at its address (it lets go of a computer that isn't paired after a while) */
async function near(t, who) {
  await t.page.invoke('portal_connect', { address: who.address })
  // (that's answered once the connection stands here: over there it can take a moment longer, and "pair" needs it)
  await until(`${who.name} sees this computer`, async () => (await who.order('status')).peers.length > 0)
}

/** A minute after Ignore or Cancel the same computer may ask again */
let asked = 0
const refused = () => (asked = Date.now())
const aMinuteLater = () => sleep(Math.max(0, asked + 61_000 - Date.now()))
/** (all of them have the same address here, and it counts for that, too) */
let guessed = -Infinity
const tenMinutesLater = () => sleep(Math.max(0, guessed + 605_000 - Date.now()))

/** Not the code */
const wrong = (code, n = 1) => String((Number(code) + n) % 1_000_000).padStart(6, '0')
/** It's typed on that computer, and that one hears that it's wrong */
async function misses(who, code, n = 1) {
  await who.order(`code ${wrong(code, n)}`)
  await who.event('pairing', (p) => p.step === 'wrong' || p.failed)
}

/** `who` asks to pair, and Show code is pressed here: the code */
async function showCode(t, who) {
  const { page } = t
  const [asks, type] = [`${who.name} wants to pair`, `Type this code on ${who.name}`]
  await until('it says who asks', () => page.on(asks))
  let code
  await page.press({ name: 'Show code', place: asks }, 'the code to type there is on screen', async () => {
    code = (await page.snap()).pairing?.code
    return code && (await page.on(type)) && (await page.text()).replace(/\D/g, '').includes(code)
  })
  return code
}

/** Somebody who doesn't see the code tries their luck */
export async function guessing(t) {
  const { page, check, studio } = t
  const somebody = await t.computer('Somebody')
  const idle = () => page.on(`Send to ${studio.name}`)
  const guess = async (code, n, left) => {
    await misses(somebody, code, n)
    await until('it says that a wrong one was typed there', () => (left ? page.says(`Wrong code typed on ${somebody.name}: ${left}.`) : page.on('Not paired')))
  }
  guessed = Date.now()
  for (const time of ['', ', and once more'])
    await check(`Another computer types three wrong codes${time}: nobody is paired; OK`, async () => {
      await near(t, somebody)
      await somebody.order('pair')
      const code = await showCode(t, somebody)
      for (const [n, left] of [[1, '2 tries left'], [2, '1 try left'], [3]]) await guess(code, n, left)
      if (!(await page.says(`The code was typed wrong 3 times on ${somebody.name}. Nothing was paired.`))) throw new Error('it doesn’t say why')
      await page.press({ name: 'OK', place: 'Not paired' }, 'back to the Send screen', idle)
    })
  await check('Another computer types wrong codes: Cancel', async () => {
    await near(t, somebody)
    await somebody.order('pair')
    const code = await showCode(t, somebody)
    for (const [n, left] of [[1, '2 tries left'], [2, '1 try left']]) await guess(code, n, left)
    somebody.now()
    await page.press({ name: 'Cancel', place: `Type this code on ${somebody.name}` }, 'nobody is paired, and the other computer is told', async () => (await idle()) && somebody.event('pairing', (p) => p.failed, 5000))
  })
  await somebody.quit()
  await t.home()
}

export async function meeting(t) {
  const { page, check, studio } = t
  const idle = () => page.on(`Send to ${studio.name}`)
  await check('Pair another computer, and there’s none: Close; Look again, and Done', async () => {
    await nearby(t)
    await until('after 15 seconds it says that there are none', () => page.on(NONE), 25_000)
    await page.press({ name: 'Close', place: NONE }, 'it closes', idle)
    await nearby(t)
    await lookAgain(t)
    await page.press({ name: 'Done', place: ADD }, 'it closes', idle)
  })

  const attic = (t.attic = await t.computer('Attic'))
  const asking = `Asking ${attic.name} to pair`
  const isAsked = async () => (await page.on(asking)) && attic.event('pairing', (p) => p.step === 'asked', 5000)
  const showsCode = async () => {
    await attic.order('show-code')
    const { code } = await attic.event('pairing', (p) => p.code)
    await until('it asks for the code', () => page.on(`Type the code shown on ${attic.name}`))
    return code
  }
  await check('Pair another computer: Type its address finds it', async () => {
    await nearby(t)
    await lookAgain(t)
    await page.press({ name: 'Type its address', place: ADD }, 'it asks for the address', () => page.on('Type its address'))
    await page.fill({ name: 'The other computer’s IP address', role: 'field' }, attic.address, 'Enter connects: the computer is on the list', () => page.has({ name: 'Pair', place: ADD }), { enter: true, ms: 20_000 })
  })
  await check('Three wrong codes: nobody is paired; Pair again asks once more', async () => {
    await page.press({ name: 'Pair', place: ADD }, 'the other computer is asked', isAsked)
    const right = await showsCode()
    const field = { name: `Code shown on ${attic.name}`, role: 'field' }
    for (const [n, left] of [[1, '2 tries left'], [2, '1 try left'], [3]])
      await page.fill(field, wrong(right, n), left ? 'Enter: it’s wrong, and it says how many tries are left' : 'the third wrong one ends it', () => (left ? page.says(left) : page.on('Not paired')), { enter: true, ms: 15_000 })
    if (!(await page.says(`That wasn’t the code shown on ${attic.name}, 3 times.`))) throw new Error('it doesn’t say why')
    if ((await t.peer(attic)).paired) throw new Error('it’s paired')
    await page.press({ name: 'Pair again', place: 'Not paired' }, 'the other computer is asked once more', isAsked)
  })
  await check('The other computer stops pairing: it says so; OK', async () => {
    await showsCode()
    await attic.order('stop-pairing')
    await until('it says so', async () => (await page.on('Not paired')) && page.says(`${attic.name} cancelled pairing.`))
    await page.press({ name: 'OK', place: 'Not paired' }, 'back to the Send screen', idle)
  })
  await t.home()

  await tenMinutesLater()
  await check('Another computer asks to pair: Ignore', async () => {
    await near(t, attic)
    await attic.order('pair')
    await until('it says who asks', () => page.on(`${attic.name} wants to pair`))
    await page.press({ name: 'Ignore', place: `${attic.name} wants to pair` }, 'nobody is paired, and it says who was ignored', async () => !(await page.snap()).pairing && (await page.says(`Ignored ${attic.name}`)) && idle())
  })
  refused()
  await attic.order('stop-pairing').catch(() => {}) // (nobody told it: it would go on waiting)
}

/** The same computer once more, and nobody looks at the window */
export async function knocking(t) {
  const { page, check, studio, attic, system } = t
  await aMinuteLater()
  let code
  const o = system.tray && (await over(t))
  if (o) await closeWindow(t)
  await check('It asks again, with the window closed: the pop-up and the menu beside the clock say who; Show code', async () => {
    await near(t, attic)
    if (!o) await attic.order('pair')
    else {
      await o.d.works()
      await o.opens(await o.comes(`${attic.name} wants to pair`, () => void attic.order('pair')), 'Open Ithmo to show the code', ['Ignore', 'Open'])
      await o.d.undisturbed()
      await o.d.rests()
      await system.tray(`${attic.name} wants to pair…`)
      await until('the window is on screen', () => t.shown())
      await o.gone()
    }
    code = await showCode(t, attic)
  })
  await check('The tenth wrong code in all locks pairing: it says so; Allow pairing again', async () => {
    const locked = async () => (await page.me()).pairingLocked
    const guess = async (n) => {
      if (await locked()) throw new Error('it was locked before the tenth')
      await misses(attic, code, n)
    }
    await guess(1)
    if (!o) await guess(2)
    else {
      await o.d.works()
      const pop = await o.opens(await o.comes('Pairing is locked', () => guess(2)), new RegExp(`^Too many wrong codes, the last from ${attic.name} `), ['Open', 'Close'])
      await o.forward(pop, 'Open', 'Settings, Devices', async () => (await page.has({ name: 'Devices', role: 'tab', place: 'Settings' }))?.on)
      await page.tidy(await page.find({ name: 'Done', place: 'Settings' }))
    }
    await until('it says so', async () => (await page.on('Not paired')) && (await page.says('Pairing is locked: too many wrong codes were typed.')) && page.says(`Last from ${attic.name}`))
    await page.tidy(await page.find({ name: 'OK', place: 'Not paired' }))
    await attic.order('pair').catch(() => {})
    await sleep(1500)
    if ((await page.snap()).pairing) throw new Error('somebody can still ask to pair')
    await attic.order('stop-pairing').catch(() => {})
    await page.press('Allow pairing again', 'it’s open again, and the words are gone', async () => !(await locked()) && !(await page.has('Allow pairing again')) && page.on(`Send to ${studio.name}`))
  })
  await check('Pairing is allowed again: nothing says any more that it’s locked', async () => {
    await sleep(1000)
    const note = await page.note()
    if (note?.title === 'Pairing is locked') throw new Error(`a note still says “${note.title}”: ${note.line}`)
  })
  await o?.end()
}

/** And this time it's paired: somebody else's computer */
export async function stranger(t) {
  const { page, check, attic, system } = t
  await aMinuteLater()
  await t.home()
  const o = system.tray && (await over(t))
  const paired = await check(`It asks once more${o ? ', and Open on the pop-up leads there' : ''}: the code typed there pairs them; it’s someone else’s`, async () => {
    await near(t, attic)
    if (!o) await attic.order('pair')
    else {
      await o.d.works()
      const pop = await o.opens(await o.comes(`${attic.name} wants to pair`, () => void attic.order('pair')), 'Open Ithmo to show the code', ['Ignore', 'Open'])
      await o.forward(pop, 'Open', 'the question', () => page.on(`${attic.name} wants to pair`))
    }
    const code = await showCode(t, attic)
    await misses(attic, code)
    await until('it says that a wrong one was typed there', () => page.says(`Wrong code typed on ${attic.name}: 2 tries left.`))
    await attic.order(`code ${code}`)
    const owner = `Paired with ${attic.name}`
    await until('they’re paired', () => page.on(owner), 15_000)
    await page.press({ name: 'Someone else’s', place: owner }, 'it’s chosen, and Done lights up', async () => (await page.find({ name: 'Done', place: owner })).off === false)
    await page.press({ name: 'Done', place: owner }, 'only files go there', async () => {
      const p = await t.peer(attic)
      return p.paired && p.yours === false && !p.clip.mine && !p.shelf.mine && page.on(/^Send to /)
    })
  })
  await o?.end()
  if (!paired) throw new Error('without Attic there’s nothing to do with several computers')
}

export async function several(t) {
  const { page, check, studio, attic, files, system } = t
  const both = [studio, attic]
  const tile = (who) => ({ name: who.name, role: 'checkbox', place: 'Computers' })
  const chosen = async (who) => (await page.find(tile(who))).on
  const choose = async (who, is) => {
    if ((await chosen(who)) !== is) await page.press(tile(who), `the next files ${is ? '' : 'don’t '}go there`, async () => (await chosen(who)) === is)
  }
  const row = (title) => (name) => ({ name, place: `Several transfers, ${title}` })
  const afterwards = async () => {
    for (const who of both) who.line.rate = Infinity
    await t.home()
  }

  await check('Two computers: a press adds one, another takes it away; one always stays', async () => {
    for (const who of both) await choose(who, true)
    await until('both get the next files', () => page.on('Send to 2 computers'))
    await choose(attic, false)
    await until('only one gets them', () => page.on(`Send to ${studio.name}`))
    await page.press(tile(studio), 'the last one stays chosen', async () => (await chosen(studio)) && page.on(`Send to ${studio.name}`))
  })

  await check('Two computers chosen: Add files, Add folder, and a click where files are dropped', async () => {
    for (const who of both) await choose(who, true)
    const on = (name) => ({ name, place: 'Send to 2 computers' })
    await picks(t, on('Drop or click to choose'), false)
    await picks(t, on('Add files'), false)
    await picks(t, on('Add folder'), true)
  })
  await check('Beside the computers: Pair another computer', async () => {
    await t.home()
    const looks = /^(Pair another computer|No (other )?computers found)$/
    await page.press({ name: ADD, place: 'Computers' }, 'it looks for more', () => page.on(looks))
    await page.tidy(await page.find({ name: /^(Done|Close)$/, place: looks }))
  })
  await t.home()

  /** Both are asked to take these: the transfers' numbers there */
  const askBoth = async (...paths) => {
    await t.home()
    for (const who of both) await choose(who, true)
    await list(t, ...paths)
    for (const who of both) who.now()
    const ids = {}
    await page.press({ name: 'Send to 2 computers' }, 'both computers are asked', async () => {
      for (const who of both) ids[who.name] ??= (await who.event('transfer', (x) => x.direction === 'in' && x.phase === 'offered', 5000)).id
      return page.on('2 waiting to be accepted')
    }, { ms: 15_000 })
    return ids
  }
  const big = files.file('two of them.mov', 100 * MB)
  const sendBoth = async () => {
    const ids = await askBoth(big)
    for (const who of both) {
      who.line.rate = SLOW
      await who.order('accept')
    }
    await until('both are on their way', () => page.on('Sending to 2 computers'), 15_000)
    return ids
  }

  await check('Two are asked: Pause waits, too, and Cancel in one row takes it back there', async () => {
    const ids = await askBoth(files.file('for both.txt'))
    const its = row(`Waiting for ${attic.name} to accept`)
    await page.greyed(its(`Pause sending to ${attic.name}`), 'nothing is on its way yet')
    let told
    await page.press(its(`Cancel sending to ${attic.name}`), 'nothing is offered there any more; the other one is still asked', async () => {
      told ??= await attic.event('transfer', (x) => x.id === ids.Attic && (x.gone || x.phase === 'cancelled'), 5000)
      return (await page.on(`Sending to ${studio.name}`)) && waits(t, studio)
    })
  })
  await afterwards()
  for (const first of both)
    await check(`One accepts and one declines: Clear in the row of ${first.name}`, async () => {
      const path = files.file(`for both, ${first.name} first.txt`)
      const ids = await askBoth(path)
      await studio.order('accept')
      await arrived(studio, ids.Studio, [path])
      await attic.order('decline')
      await until('it says what became of each', () => page.on('1 done · 1 declined'))
      const title = first === studio ? `Sent to ${studio.name}` : `${attic.name} declined`
      await page.press(row(title)('Clear'), 'its row goes', async () => !(await t.transfer(first)))
      await afterwards()
    })
  await afterwards()
  // (Mission 12, item 11; to three computers: a_send_to_several_computers_is_said_once… in tests/news.rs)
  if (system.tray) {
    const o = await over(t)
    await check('Sent to two computers, with another program in front: one pop-up, once the last one has it', async () => {
      const path = files.file('for both at once.txt')
      const ids = await askBoth(path)
      await o.gone()
      await o.d.works()
      await studio.order('accept')
      await arrived(studio, ids.Studio, [path])
      await sleep(3000)
      if (await o.d.window()) throw new Error(`it says “${(await o.d.pop())?.title}”, and ${attic.name} doesn’t have it yet`)
      const pop = await o.comes('for both at once.txt sent', () => void attic.order('accept'))
      await o.opens(pop, new RegExp(`^To (${studio.name} and ${attic.name}|${attic.name} and ${studio.name})$`), [])
      await o.d.undisturbed()
    })
    await o.end()
    await afterwards()
  }
  await check('One takes nothing from here (Never): its row says so; Cancel', async () => {
    await attic.order('incoming never')
    await choose(studio, true)
    await choose(attic, true)
    const path = files.file('not for everybody.txt')
    await list(t, path)
    studio.now()
    await page.press({ name: 'Send to 2 computers' }, 'the one that takes files is asked', () => studio.event('transfer', (x) => x.direction === 'in' && x.phase === 'offered', 5000))
    await studio.order('accept')
    const blocked = new RegExp(`^Several transfers, ${attic.name} doesn’t accept files from this computer$`)
    await page.press({ name: 'Cancel', place: blocked }, 'its row goes', async () => !(await t.transfer(attic)), { ms: 20_000 })
  })
  await attic.order('incoming ask')
  await afterwards()

  /** One row's own keys: Pause and Resume, Cancel with Keep, and Stop at the end, while the other
      one goes on. `way`: "Sending to Attic", "Receiving from Attic"; `both`: the heading then */
  const itsKeys = async (way, both) => {
    const does = way[0].toLowerCase() + way.slice(1)
    const [its, paused] = [row(way), row(`${way}: paused`)]
    const running = async (who) => (await t.transfer(who))?.phase === 'running'
    const asks = (on) => page.press(on(`Cancel ${does}`), 'it asks first', async () => (await page.says(way.startsWith('Sending') ? `Stop sending? Nothing is kept on ${attic.name}.` : `Stop receiving? What arrived is removed; it stays on ${attic.name}.`)) && page.has(on('Stop')))
    const pauses = () => page.press(its(`Pause ${does}`), 'only this one is paused', async () => (await page.on('1 moving · 1 paused')) && (await t.transfer(attic)).pausedBy === 'here' && running(studio))
    await asks(its)
    await page.press(its('Keep'), 'it goes on', async () => (await page.has(its(`Pause ${does}`))) && running(attic))
    await pauses()
    await asks(paused)
    await page.press(paused('Keep'), 'it stays paused', async () => (await page.has(paused(`Resume ${does}`))) && !(await running(attic)))
    await page.press(paused(`Resume ${does}`), 'it goes on', async () => (await page.on(both)) && running(attic), { ms: 15_000 })
    await pauses()
    await asks(paused)
    attic.now()
    let told
    await page.press(paused('Stop'), 'it’s cancelled there, and the other one goes on', async () => {
      told ??= await attic.event('transfer', (x) => x.phase === 'cancelled', 5000)
      return (await page.on(way.replace(attic.name, studio.name))) && running(studio)
    }, { ms: 15_000 })
  }
  await check('Two at a time: Pause and Resume in one row, Cancel asks first; Keep, Stop; the other one goes on', async () => {
    await sendBoth()
    await itsKeys(`Sending to ${attic.name}`, 'Sending to 2 computers')
  })
  await check('Both stopped: Send again in one row, Clear in the other', async () => {
    if (!(await page.on(`Sending to ${studio.name}`).catch(() => false))) throw new Error('nothing is going to Studio any more')
    await studio.order('cancel')
    await until('both rows are there', () => page.on('2 stopped'))
    attic.line.rate = Infinity
    attic.now()
    let again
    await page.press(row(`Cancelled: ${attic.name}`)('Send again'), 'this computer is asked once more', async () => {
      again ??= await attic.event('transfer', (x) => x.direction === 'in' && x.phase === 'offered', 5000)
      return (await page.on(`Sending to ${attic.name}`)) && waits(t, attic)
    })
    await attic.order('accept')
    await arrived(attic, again.id, [big])
    await until('it says so', () => page.on('1 done · 1 stopped'))
    await page.press(row(`Cancelled: ${studio.name}`)('Clear'), 'its row goes', async () => !(await t.transfer(studio)) && page.on('Sent'))
  })
  await afterwards()

  // Mission 12, item 10: a delivery that was done meanwhile showed nowhere
  await check('A delivery is done while something goes to the other computer: a note says so, Show brings up Received, and Done leads back', async () => {
    await choose(studio, false)
    await page.invoke('portal_set_incoming', { peerId: studio.id, value: 'always' })
    const id = await moving(t, attic, files.file('goes on.bin', 60 * MB))
    await studio.send(files.file('beside it.txt', 300))
    await until('a note says that it arrived', async () => /beside it\.txt.*arrived/.test((await page.note())?.title ?? ''), 15_000)
    // (the note is there at once; for a moment the list for two is still going, and that's the title that's read)
    await until('what’s going there has the screen', () => page.on(`Sending to ${attic.name}`), 3000)
    await page.press({ name: 'Show', place: /^Note “beside it/ }, 'Received is there, and the note is gone', async () => (await page.on('Received')) && !(await page.note()))
    await page.press({ name: 'Done', place: 'Received' }, 'the other one is on the screen again, and still going', async () => (await page.on(`Sending to ${attic.name}`)) && (await t.transfer(attic))?.id === id)
    // (what came from Studio meanwhile is there to stay: only what's going to Attic leaves nothing)
    attic.nothingKept = await nothingKept(t, attic)
    await stops(t, attic, `Sending to ${attic.name}`)
  })
  // (whatever became of that: the ones after it count on being asked)
  await page.invoke('portal_set_incoming', { peerId: studio.id, value: 'ask' })
  await afterwards()
  await choose(studio, true)

  await check('Two at a time, and files are added: they go to both, and can be taken back', async () => {
    await sendBoth()
    await picks(t, { name: 'Files', place: 'Several transfers' }, false)
    await picks(t, { name: 'Folder', place: 'Several transfers' }, true)
    await t.handOver(files.file('for both, later.txt'))
    await until('they wait behind what’s going', async () => (await page.snap()).next.length === 2 && page.on('Sending to 2 computers'))
    for (const left of [1, 0]) await page.press({ name: 'Don’t send for both, later.txt', place: 'Several transfers', nth: 0 }, 'they’re off again for this computer', async () => (await page.snap()).next.length === left)
  })
  await check('Two at a time, and one loses its connection: its row says so; Try again now, Keep, Stop', async () => {
    if (!(await page.on('Sending to 2 computers').catch(() => false))) await sendBoth()
    attic.line.cut()
    await until('its row says so', async () => (await page.on('1 moving · 1 reconnecting')) && page.says(/\d+% · reconnecting/), 20_000)
    const [its, cancel] = [row(`Sending to ${attic.name}`), `Cancel sending to ${attic.name}`]
    // Mission 12 §5
    await page.press(its(`Try to reach ${attic.name} again now`), 'it tries at once', async () => (await page.asked('portal_try_now')).length === 1 && (await t.transfer(attic)).trying === true)
    await page.press(its(cancel), 'it asks first', () => page.has(its('Stop')))
    await page.press(its('Keep'), 'it goes on looking', async () => (await page.has(its(cancel))) && /^(reconnecting|looking)$/.test((await t.transfer(attic)).shown))
    await page.press(its(cancel), 'it asks first', () => page.has(its('Stop')))
    await page.press(its('Stop'), 'it’s cancelled, and the other one goes on', () => page.on(`Sending to ${studio.name}`))
  })
  attic.line.heal()
  await afterwards()
  await until('Attic is connected again', async () => (await t.peer(attic)).online, 60_000)

  const offers = (who) => row(`${who.name} wants to send`)
  const bothSend = async (...paths) => {
    await t.home()
    for (const [i, who] of both.entries()) await who.send(paths[i])
    await until('it says that two are waiting', () => page.on('2 waiting for you'), 15_000)
  }
  await check('Both send at a time: Decline in one row', async () => {
    await bothSend(files.file('from Studio.txt'), files.file('from Attic.txt'))
    attic.now()
    await page.press(offers(attic)('Decline'), 'that computer is told, and the other one still waits', async () => (await page.on(new RegExp(`^${studio.name} wants to send you `))) && attic.event('transfer', (x) => x.phase === 'declined', 5000))
  })
  await afterwards()
  await check(`Both send at a time: Accept in one row; ${SHOW} and Clear in the rows of what came`, async () => {
    await bothSend(files.file('one from there.txt'), files.file('one from elsewhere.txt'))
    await page.press(offers(studio)('Accept'), 'it arrives, and the other one still waits', async () => (await page.on(new RegExp(`^${attic.name} wants to send you `))) && (await t.transfer(studio)).phase === 'done', { ms: 15_000 })
    await page.press({ name: 'Accept' }, 'it arrives, too', () => page.on('2 done'), { ms: 15_000 })
    const its = row(`Received from ${studio.name}`)
    await shows(t, its(SHOW), join((await t.transfer(studio)).result.savedTo, 'one from there.txt'))
    await page.press(its('Clear'), 'its row goes', async () => !(await t.transfer(studio)) && page.on('Received'))
  })
  await afterwards()
  await check('Both send at a time, slowly: the next files for both wait; Pause, Resume, Cancel in one row; Keep, Stop', async () => {
    for (const who of both) who.line.rate = SLOW
    const second = files.file('two of them, too.mov', 100 * MB)
    await bothSend(big, second)
    await page.press(offers(studio)('Accept'), 'it starts to arrive', async () => (await t.transfer(studio)).phase === 'running')
    // (one that's moving and one that asks: the question is a row, too)
    await page.press(offers(attic)('Accept'), 'both arrive at a time', () => page.on('Receiving from 2 computers'), { ms: 15_000 })
    await list(t, files.file('for both, afterwards.txt'))
    await page.press({ name: 'Send next to 2 computers' }, 'they wait behind what’s coming', async () => (await page.snap()).next.length === 2 && page.on('Receiving from 2 computers'))
    for (const left of [1, 0]) await page.press({ name: 'Don’t send for both, afterwards.txt', place: 'Several transfers', nth: 0 }, 'they’re off again for this computer', async () => (await page.snap()).next.length === left)
    await itsKeys(`Receiving from ${attic.name}`, 'Receiving from 2 computers')
  })
  await check('Both send at a time, slowly: Stop in one row, while it’s on its way', async () => {
    if (!(await page.on(`Receiving from ${studio.name}`).catch(() => false))) throw new Error('nothing comes from Studio any more')
    await attic.send(files.file('one more from there.mov', 40 * MB))
    await page.press(offers(attic)('Accept'), 'both arrive at a time', () => page.on('Receiving from 2 computers'), { ms: 15_000 })
    const its = row(`Receiving from ${attic.name}`)
    await page.press(its(`Cancel receiving from ${attic.name}`), 'it asks first', () => page.has(its('Stop')))
    attic.now()
    let told
    await page.press(its('Stop'), 'it’s cancelled there, and the other one goes on', async () => {
      told ??= await attic.event('transfer', (x) => x.phase === 'cancelled', 5000)
      return page.on(`Receiving from ${studio.name}`)
    }, { ms: 15_000 })
  })
  await afterwards()

  const everybody = 'Send to 2 computers'
  for (const who of both) await choose(who, true)
  await until('both are chosen', () => page.on(everybody))
  if (await page.has({ name: 'See all', place: everybody }))
    await check('Two computers chosen: Recent is there as ever, with × and See all', async () => {
      const rows = async () => (await page.keys()).filter((k) => /^Remove .+ from Recent$/.test(k.name)).length
      const before = await rows()
      await page.press({ name: /^Remove .+ from Recent$/, place: everybody, nth: 0 }, 'this row is gone', async () => (await rows()) === before - 1)
      await page.press({ name: 'See all', place: everybody }, 'History opens', () => page.on('History'))
      await page.press({ name: 'Close', place: 'History' }, 'it closes', () => page.on(everybody))
    })
  else t.checks.note('with two computers there’s no room for Recent in this window')

  if (t.clipboard)
    await check('Someone else’s computer gets the clipboard only by hand', async () => {
      const has = async (who) => (await who.status()).clipboard?.text
      await system.copy({ text: 'Not for everybody' })
      await until('it’s on this person’s other computer', async () => (await has(studio)) === 'Not for everybody')
      await sleep(1500)
      if ((await has(attic)) === 'Not for everybody') throw new Error('it went to someone else’s computer')
      const SCREEN = 'Copy here, paste there'
      await t.go('Clipboard', SCREEN)
      await page.press({ name: 'Send clipboard', place: SCREEN }, 'it’s on both computers’ clipboards', async () => (await has(attic)) === 'Not for everybody')
      await page.press({ name: 'Change', place: SCREEN }, 'the small card with every computer opens', () => page.says('Someone else’s: send by hand only'))
      const theirs = { name: `Share your clipboard with ${attic.name}`, role: 'switch' }
      await page.greyed(theirs, 'it’s someone else’s computer')
      await page.key('Escape')
      await system.copy({ text: 'By the menu' })
      await system.tray('Send clipboard to', attic.name)
      await until('the menu beside the clock sends it there, too', async () => (await has(attic)) === 'By the menu')
    })
  await t.home()
}

/** (Ithmo was started anew since it was asked three times, so it hears of it again) */
export async function ignoring(t) {
  const { page, check, attic, system } = t
  if (!system.tray || !attic) return
  const o = await over(t)
  await check('Another computer asks to pair: Ignore on the pop-up', async () => {
    await near(t, attic)
    await o.d.works()
    const pop = await o.opens(await o.comes(`${attic.name} wants to pair`, () => void attic.order('pair')), 'Open Ithmo to show the code', ['Ignore', 'Open'])
    await o.presses(pop, 'Ignore', 'nobody is paired', async () => !(await page.snap()).pairing)
    await o.d.undisturbed()
  })
  await attic.order('stop-pairing').catch(() => {})
  await o.end()
}

/** The other computer has a version of Ithmo that can't talk to this one */
export async function versions(t) {
  const { page, check, studio } = t
  const { appVersion } = await page.me()
  const looked = async () => (await page.invoke('portal_update_status'))?.checkedMs ?? 0
  for (const [what, app, says] of [
    ['a newer version', '99.0.0', 'Update this computer'],
    ['an older version', '0.1.0', `${studio.name} needs an update`],
    ['the same version, and still can’t talk to this one', appVersion, `${studio.name} isn’t compatible`],
  ])
    await check(`The other computer has ${what}: ${says}`, async () => {
      await studio.anew('--app', app, '--speaks', '99')
      await until('it says so', () => page.on(says), 60_000)
      const updates = { name: 'Check for updates', place: says }
      if (app === '99.0.0') {
        const before = await looked()
        await page.press(updates, 'it looked once more', async () => (await looked()) > before, { ms: 30_000 })
      } else if (await page.has(updates)) throw new Error('this computer isn’t the one to update')
      const { calls } = studio.line
      await page.press({ name: 'Try again', place: says }, 'the other computer is called once more', async () => (await page.asked('portal_retry')).length === 1 && studio.line.calls > calls)
    })
  await check('The other computer has the right version again: they’re connected by themselves', async () => {
    await studio.anew()
    await until('it’s the Send screen again', () => page.on(`Send to ${studio.name}`), 60_000)
  })
}

/** The end of a pairing, from here and from there; and files on the list with nobody paired */
export async function parting(t) {
  const { page, check, attic } = t
  if (attic)
    await check('Devices: Remove, really', async () => {
      await t.settings('Devices')
      const on = (name) => ({ name, place: 'Settings, Devices' })
      await page.press(on(`More for ${attic.name}`), 'its small menu opens', () => page.has({ name: 'Remove…', role: 'menuitem' }))
      await page.press({ name: 'Remove…', role: 'menuitem' }, 'it asks first', () => page.has(on('Remove')))
      await page.press(on('Remove'), 'neither knows the other as paired', async () => !(await t.peer(attic))?.paired && !(await attic.status()).peers.some((p) => p.paired) && !(await page.has(on(`More for ${attic.name}`))))
    })
  await t.home()
}
export async function goodbye(t) {
  const { page, check, studio, files } = t
  await check('The other computer removes the pairing: it says so; Pair again, and OK', async () => {
    const gone = `${studio.name} removed this pairing`
    await studio.order('forget')
    await until('it says so', () => page.on(gone))
    // (it was asked three times at the start, too)
    await tenMinutesLater()
    await near(t, studio)
    studio.now()
    await page.press({ name: 'Pair again', place: gone }, 'the other computer is asked', async () => (await page.on(`Asking ${studio.name} to pair`)) && studio.event('pairing', (p) => p.step === 'asked', 5000))
    await page.tidy(await page.find({ name: 'Cancel', place: `Asking ${studio.name} to pair` }))
    await until('it says so again', () => page.on(gone))
    await page.press({ name: 'OK', place: gone }, 'it’s one of the computers nearby', async () => !(await t.peer(studio))?.revoked && page.on(/^(Looking for your computers…|No (other )?computers found)$/))
  })
  await check('Files on the list, and nobody’s paired: Pair', async () => {
    await list(t, files.file('for whom.txt'))
    await page.press({ name: 'Pair', place: '1 item' }, 'it looks for computers', () => page.on(/^(Pair another computer|No (other )?computers found)$/))
  })
}
