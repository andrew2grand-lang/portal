/* The clipboard: what's copied here is ready to paste on the other computer, by itself or with
   Send clipboard. The system's own clipboard is filled and read from outside Ithmo, and the
   second computer says what it holds. (Linux: Ithmo has no clipboard there, only the keys.) */
import { writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { sleep, until } from '../lib/wait.mjs'
import { closeWindow } from './window.mjs'

const SCREEN = 'Copy here, paste there'
const HOUR = 3_600_000

export async function clipboard(t) {
  const { page, check, studio, system } = t
  const on = (name) => ({ name, place: SCREEN })
  const card = { name: `Share your clipboard with ${studio.name}`, role: 'switch', place: '“Share your clipboard with”' }
  const mine = async () => (await t.peer(studio)).clip.mine
  const paused = async () => (await page.me()).clipboardPaused
  const theirs = async () => (await studio.status()).clipboard
  let copies = 0
  /** Somebody copies something here that wasn't there before */
  const copy = async (more = {}) => {
    const text = `Copied for the ${++copies}. time`
    await system.copy({ text, ...more })
    return text
  }
  const goes = async () => {
    const text = await copy()
    await until('what’s copied here is on the other computer’s clipboard', async () => (await theirs())?.text === text)
  }
  const stays = async (more) => {
    const text = await copy(more)
    await sleep(2500)
    if ((await theirs())?.text === text) throw new Error('what’s copied here went to the other computer')
  }

  await t.go('Clipboard', SCREEN)
  if (t.clipboard) await check('What’s copied here is on the other computer by itself', goes)

  await check('The clipboard’s switch at the top: off, and on again', async () => {
    const key = { name: 'Clipboard sync', role: 'switch', place: 'Window' }
    await page.press(key, 'nothing that’s copied goes anywhere', async () => (await paused()) === 0 && (await page.find(key)).on === false)
    if (t.clipboard) await stays()
    await page.press(key, 'what’s copied goes again', async () => (await paused()) === null && (await page.find(key)).on === true)
    if (t.clipboard) await goes()
  })
  for (const [what, opens] of [
    ['Change', on('Change')],
    ['the words beside the switch at the top', { name: 'Clipboard sync', role: 'button', place: 'Window' }],
  ])
    await check(`Who the clipboard is shared with (${what}): one computer off, and on again`, async () => {
      await page.press(opens, 'the small card with every computer opens', () => page.has(card))
      await page.press(card, 'nothing that’s copied goes there', async () => (await mine()) === false && (await page.find(card)).on === false)
      if (t.clipboard) await stays()
      await page.press(card, 'what’s copied goes there again', async () => (await mine()) === true && (await page.find(card)).on === true)
      if (t.clipboard) await goes()
      await page.key('Escape')
      await until('Esc closes the card', async () => !(await page.has(card)))
    })
  await check('More clipboard options: a pause of one hour, and on again', async () => {
    const more = () => page.press(on('More clipboard options'), 'its small menu opens', () => page.has({ role: 'menuitem' }))
    await more()
    await page.press({ name: 'Pause for 1 hour', role: 'menuitem' }, 'nothing goes for an hour', async () => Math.abs((await paused()) - Date.now() - HOUR) < 60_000)
    if (t.clipboard) await stays()
    await more()
    await page.press({ name: 'Turn clipboard sync on', role: 'menuitem' }, 'what’s copied goes again', async () => (await paused()) === null)
    if (t.clipboard) await goes()
  })
  if (!t.clipboard) {
    await check('Send clipboard: it says why it can’t', () => page.press(on('Send clipboard'), 'it says why it can’t', () => page.says(/clipboard (is|isn’t|can’t|sync)|didn’t work/i)))
    return t.home()
  }

  await check('Send clipboard sends it once, also while nothing goes by itself', async () => {
    await page.invoke('portal_pause_clip_sync', { minutes: null })
    const text = await copy()
    await sleep(1500)
    if ((await theirs())?.text === text) throw new Error('it went by itself')
    await page.press(on('Send clipboard'), 'it’s on the other computer’s clipboard', async () => (await theirs())?.text === text && page.says(`Sent to ${studio.name}`))
    await page.invoke('portal_resume_clip_sync')
  })
  await check('What’s copied there is on this computer’s clipboard; Recent: Copy brings an older one back', async () => {
    const holds = async () => (await system.clipboard()).text
    for (const text of ['The first one from there', 'The second one from there']) {
      await studio.order(`clip ${text}`)
      await until('it’s on this computer’s clipboard', async () => (await holds()) === text)
      await until('it’s in Recent, with where it’s from', async () => (await page.says(text)) && page.says(`From ${studio.name}`))
    }
    await page.press({ ...on('Copy'), nth: 1 }, 'the older one is on the clipboard again', async () => (await holds()) === 'The first one from there')
  })
  await check('Recent: Keep on Shelf', async () => {
    const before = (await page.snap()).shelf.length
    await page.press({ ...on('Keep on Shelf'), nth: 0 }, 'it’s on the Shelf, with where it came from', async () => {
      const { shelf } = await page.snap()
      return shelf.length === before + 1 && shelf.some((i) => i.kept)
    })
    await page.invoke('portal_shelf_remove', { ids: null })
  })

  // (it's said on every screen: in the card on this one, above the card on the others)
  for (const [where, place, letters] of [
    ['here', SCREEN, 'ab'],
    ['on the Send screen', 'Window', 'cd'],
  ]) {
    await check(`Too big for a clipboard: it says so ${where}; Dismiss, or Send as file`, async () => {
      const said = () => page.says('Too big for the clipboard.')
      const copied = async (letter) => {
        const path = join(t.root, `big ${letter}.txt`)
        writeFileSync(path, letter.repeat(9 * 1024 * 1024))
        await system.copy({ textOf: path })
        await until('it says that this is too big', said, 15_000)
      }
      if (place !== SCREEN) await t.home()
      await copied(letters[0])
      await page.press({ name: 'Dismiss', place }, 'the words go', async () => !(await said()) && !(await page.snap()).clipNotice)
      await copied(letters[1])
      studio.now()
      let offered
      await page.press({ name: 'Send as file', place }, 'the other computer is asked to take it as a file', async () => {
        offered ??= await studio.event('transfer', (x) => x.direction === 'in' && x.phase === 'offered', 8000)
        return JSON.stringify(offered).includes('Clipboard text.txt')
      }, { ms: 12_000 })
      await studio.order('decline')
    })
    await t.home()
  }
  await t.go('Clipboard', SCREEN)

  await check('Files copied in the file manager: Send clipboard offers to send them', async () => {
    const path = t.files.file('copied there.txt')
    /** Two keys offer it: one on this screen, one at the foot of every screen */
    for (const key of [on(`Send 1 file to ${studio.name}`), { name: `Send it to ${studio.name}`, place: 'Window' }]) {
      await t.go('Clipboard', SCREEN)
      await system.copy({ files: [path] })
      await page.press(on('Send clipboard'), 'it says that there’s a file on the clipboard, with a key to send it', () => page.has(key))
      studio.now()
      let offered
      await page.press(key, 'the other computer is asked to take this file', async () => {
        offered ??= await studio.event('transfer', (x) => x.direction === 'in' && x.phase === 'offered', 5000)
        return JSON.stringify(offered).includes('copied there.txt')
      })
      await studio.order('decline')
      await t.home()
    }
  })

  await t.go('Clipboard', SCREEN)
  await check('Copied from a password manager: it stays here, and a small note says so', async () => {
    const text = await copy({ private: true })
    await until('the note is there', () => page.says('Not shared'))
    await page.press({ name: 'Dismiss', place: 'Pop-up' }, 'the note goes', async () => !(await page.says('Not shared')))
    await sleep(1500)
    if ((await theirs())?.text === text) throw new Error('it went to the other computer')
    if (await page.says(text)) throw new Error('it’s in Recent')
    await page.press(on('Send clipboard'), 'it says why it isn’t sent, with the way to the Shelf', () => page.has({ name: 'Open the Shelf', place: 'Window' }))
    if ((await theirs())?.text === text) throw new Error('Send clipboard sent it')
    await page.press({ name: 'Open the Shelf', place: 'Window' }, 'the Shelf opens', () => page.on('Shelf'))
  })
  await t.home()
  // With the window closed, and nothing going by itself
  for (const [how, send] of [
    [`Beside the clock: Send clipboard to ${studio.name}`, () => system.tray(`Send clipboard to ${studio.name}`)],
    ['The shortcut sends the clipboard from anywhere', () => system.shortcut()],
  ])
    await check(how, async () => {
      await closeWindow(t)
      await page.invoke('portal_pause_clip_sync', { minutes: null })
      const text = await copy()
      await send()
      await until('it’s on the other computer’s clipboard', async () => (await theirs())?.text === text)
    })
  await page.invoke('portal_resume_clip_sync')
  await t.home()
}
