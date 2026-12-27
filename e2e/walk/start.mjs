/* The first start, as a person meets it: the welcome, looking for computers, pairing by the code,
   "Is this your computer?", the question about the clipboard. */
import { readFileSync } from 'node:fs'
import { until } from '../lib/wait.mjs'
import { triesAgain } from './common.mjs'
import { allOfIt, ownButtons } from './window.mjs'

const links = readFileSync(new URL('../../src/links.ts', import.meta.url), 'utf8')
const DOWNLOAD = /download: '([^']+)'/.exec(links)[1]
const LOOKING = 'Looking for your computers…'
const NONE = 'No computers found'

export async function welcome(t) {
  const { page, check } = t
  const sheet = /^“How others see/
  const open = async () => !!(await page.has({ name: 'Done', place: sheet }))
  const closed = async () => !(await open())
  const change = (place) => page.press({ name: 'Change', place }, 'the sheet with the name and the kind opens', open)
  const isOn = (name) => async () => (await page.has({ name, role: 'radio', place: sheet }))?.on === true

  await check('Ithmo opens by itself, with the welcome', async () => {
    await until('its window is on screen', () => t.shown(), 30_000)
    await until('it says welcome', () => page.on('Welcome to Ithmo'))
  })
  await allOfIt(t)
  await ownButtons(t, 'at the first start')

  await check('The welcome’s sheet: Desktop, Laptop, and Cancel changes nothing', async () => {
    const before = await page.me()
    await change('Welcome to Ithmo')
    for (const kind of ['Desktop', 'Laptop']) await page.press({ name: kind, role: 'radio' }, 'this kind is chosen', isOn(kind))
    await page.fill({ name: 'Name', role: 'field' }, 'Not This', 'the field takes the name', () => page.exec('return document.activeElement.value === "Not This"'))
    await page.press({ name: 'Cancel', place: sheet }, 'the sheet closes', closed)
    const after = await page.me()
    if (after.name !== before.name || after.kindChoice !== before.kindChoice) throw new Error(`Cancel kept it: ${after.name}, ${after.kindChoice}`)
  })
  await check('The welcome’s sheet: Done keeps the kind, Enter the name', async () => {
    for (const [kind, is] of [
      ['Desktop', 'desktop'],
      ['Laptop', 'laptop'],
    ]) {
      await change('Welcome to Ithmo')
      await page.press({ name: kind, role: 'radio' }, 'this kind is chosen', isOn(kind))
      await page.press({ name: 'Done', place: sheet }, 'the core keeps the kind', async () => {
        const me = await page.me()
        return me.kindChoice === is && me.kind === is && closed()
      })
    }
    t.ledger.calls('<computer>', ['Front Desk'])
    await change('Welcome to Ithmo')
    await page.fill({ name: 'Name', role: 'field' }, 'Front Desk', 'Enter keeps the name', async () => (await page.me()).name === 'Front Desk' && closed(), { enter: true })
  })
  // Mission 10 §2: no tour. Get started goes to the normal pairing screen
  await check('The welcome: Get started, no tour', async () => {
    // (it has been looking since it started: after 15 seconds it says that there are none)
    await page.press('Get started', 'the welcome is over, and Ithmo looks for computers', async () => (await page.me()).firstRun === 'done' && ((await page.heading()) === NONE || page.on(LOOKING)))
    if (await page.says(/\b1 of 4\b|Skip tour/)) throw new Error('the tour is still there')
  })
}

export async function looking(t) {
  const { page, check, studio, clipboard } = t
  const none = () => until('after 15 seconds it says that there are none', () => page.on(NONE), 25_000)
  const connecting = () => page.on('Type its address')
  const address = { name: 'The other computer’s IP address', role: 'field' }

  await check('Looking for computers: Type its address, and back', async () => {
    // (its 15 seconds began when Ithmo started, and could end between two presses here: 15 new ones)
    await none()
    await page.press('Look again', 'it looks once more', () => page.on(LOOKING))
    await page.press({ name: 'Type its address', place: LOOKING }, 'it asks for the address', connecting)
    await page.press({ name: 'Cancel', place: 'Type its address' }, 'back to looking', () => page.on(/^(Looking for|No computers)/))
  })
  await check('No computers found: Look again', async () => {
    await none()
    await page.press('Look again', 'it looks once more', () => page.on(LOOKING))
  })
  await check('No computers found: Copy the download link', async () => {
    await none()
    const key = 'Copy the download link'
    if (!clipboard) {
      await page.press(key, 'a note says that it can’t', () => page.notes('The link wasn’t copied'))
      return triesAgain(t, 'The link wasn’t copied', 'portal_copy_text')
    }
    await t.system.copy({ text: 'something else' })
    await page.press(key, 'the link is on the clipboard', async () => (await t.system.clipboard()).text === DOWNLOAD && page.says('Download link copied'))
  })
  await check('Type its address: an address that doesn’t answer is said', async () => {
    await none()
    await page.press({ name: 'Type its address', place: NONE }, 'it asks for the address', connecting)
    await page.fill(address, '127.0.0.1:9', 'Connect lights up', async () => (await page.has({ name: 'Connect', place: 'Type its address' }))?.off === false)
    await page.press({ name: 'Connect', place: 'Type its address' }, 'it says that nobody answered', () => page.says('Nothing answered at 127.0.0.1.'), { ms: 20_000 })
  })
  await check('Type its address: the other computer’s address finds it', async () => {
    await page.fill(address, studio.address, 'Enter connects: the computer is on the list', () => page.has({ name: 'Pair', place: LOOKING }), { enter: true, ms: 20_000 })
    if (!(await page.says(studio.name))) throw new Error('its name isn’t there')
  })
}

export async function pairing(t) {
  const { page, check, studio } = t
  const code = { name: `Code shown on ${studio.name}`, role: 'field' }
  const type = `Type the code shown on ${studio.name}`
  const pair = () => page.press({ name: 'Pair', place: LOOKING }, 'the other computer is asked', async () => (await page.on(`Asking ${studio.name} to pair`)) && studio.event('pairing', (p) => p.step === 'asked', 5000))
  const shownCode = async () => {
    await studio.order('show-code')
    const { code: digits } = await studio.event('pairing', (p) => p.code)
    await until('it asks for the code', () => page.on(type))
    return digits
  }

  await check('Pair, then Cancel while it’s asked: nobody is paired', async () => {
    await pair()
    await page.press({ name: 'Cancel', place: `Asking ${studio.name} to pair` }, 'back to the list, and the other computer knows', async () => (await page.on(LOOKING)) && studio.event('pairing', (p) => p.failed, 5000))
  })
  await check('Pair, then Cancel instead of the code: nobody is paired', async () => {
    await pair()
    await shownCode()
    await page.press({ name: 'Cancel', place: type }, 'back to the list, and the other computer knows', async () => (await page.on(LOOKING)) && studio.event('pairing', (p) => p.failed, 5000))
    if ((await t.peer(studio)).paired) throw new Error('it’s paired')
  })
  const paired = await check('Pair with the code: a wrong one is said, the right one pairs', async () => {
    await pair()
    const right = await shownCode()
    const wrong = String((Number(right) + 1) % 1_000_000).padStart(6, '0')
    const ready = async () => (await page.has({ name: 'Pair', place: type }))?.off === false
    await page.fill(code, wrong, 'six digits light up Pair', ready)
    await page.press({ name: 'Pair', place: type }, 'it says that this isn’t the code', () => page.says('That’s not it.'), { ms: 15_000 })
    await page.fill(code, right, 'six digits light up Pair', ready)
    await page.press({ name: 'Pair', place: type }, 'they’re paired', () => page.on(`Paired with ${studio.name}`), { ms: 15_000 })
    if (!(await t.peer(studio)).paired) throw new Error('the core doesn’t know it as paired')
    await studio.event('pairing', (p) => p.step === 'paired')
  })
  if (!paired) throw new Error('without a paired computer there’s nothing more to walk through')
  t.paired = true

  const owner = `Paired with ${studio.name}`
  await check('Is this your computer? It’s mine', async () => {
    const done = { name: 'Done', place: owner }
    if (!(await page.find(done)).off) throw new Error('Done can be pressed before anything is chosen')
    for (const whose of ['Someone else’s', 'It’s mine'])
      await page.press({ name: whose, place: owner }, 'it’s chosen, and Done lights up', async () => (await page.has({ name: whose, place: owner }))?.on === true && (await page.has(done))?.off === false)
    await page.press(done, 'the core knows it as this person’s own', async () => (await t.peer(studio)).yours === true && page.on(`Send to ${studio.name}`))
    await studio.order('yours')
  })
  await check('Share your clipboard with it? Yes', () =>
    page.press({ name: 'Yes', place: 'Window' }, 'copies made here go there', async () => {
      const { clip } = await t.peer(studio)
      return clip.mine && !clip.ask && !(await page.has({ name: 'Yes', place: 'Window' }))
    }),
  )
}

/** The first time on a screen a small tip comes up where a note would stand, a moment later (§8.1): what it's
    about, and what to do */
export const tipIsUp = (t, title, line) =>
  until(`the tip “${title}” is there`, async () => {
    const tip = await t.page.tip()
    if (tip?.title === title && tip.line === line) return true
    throw new Error(tip ? `it says “${tip.title}”: ${tip.line}` : 'there’s none')
    // (good news stands in the same place first, for 6 seconds: Mission 12, item 33)
  }, 16_000)
export const closesTip = (t) => t.page.press({ name: 'Dismiss', place: 'Tip' }, 'the tip goes', async () => !(await t.page.tip()))
/** This screen, for the first time */
export async function firstTime(t, name, screen, title, line) {
  await t.page.press({ name, place: 'Places' }, 'this screen opens', () => t.page.on(screen))
  await tipIsUp(t, title, line)
}
export const SHELF_TIP = ['Keep things for later', 'What you put here shows on all your computers. The lock keeps an item private.']

/** (Send's own comes up once there's something in Recent, so that it never lies over Add files:
    help.mjs has it) */
export async function tips(t) {
  const { page, check, studio } = t
  await check('Clipboard: it opens, and its first tip leads to who it’s shared with', async () => {
    const title = 'Copy here, paste there'
    await firstTime(t, 'Clipboard', title, title, `Copy something now, then paste it on ${studio.name}.`)
    const card = { name: `Share your clipboard with ${studio.name}`, role: 'switch' }
    await page.press({ name: 'Choose computers', place: `Tip “${title}”` }, 'the tip goes, and the small card with every computer opens', async () => !(await page.tip()) && page.has(card))
    await page.key('Escape')
    await until('Esc closes the card', async () => !(await page.has(card)))
  })
  await check('Shelf: it opens, and its first tip goes with its ×', async () => {
    await firstTime(t, 'Shelf', 'Shelf', ...SHELF_TIP)
    await closesTip(t)
  })
  await t.home()
}
