/* The clipboard: what's copied here is ready to paste on the other computer, by itself or with
   Send clipboard. The system's own clipboard is filled and read from outside Ithmo, and the
   second computer says what it holds. (Linux: Ithmo has no clipboard there, only the keys.) */
import { spawn } from 'node:child_process'
import { copyFileSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { homedir, tmpdir } from 'node:os'
import { basename, join } from 'node:path'
import { log } from '../lib/app.mjs'
import { sleep, until } from '../lib/wait.mjs'
import { closesNote, MB, SLOW } from './common.mjs'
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

  /** What goes wrong meanwhile doesn't leave it paused: on the first Mac every check after it failed, too */
  const whilePaused = async (steps) => {
    await page.invoke('portal_pause_clip_sync', { minutes: null })
    try {
      await steps()
    } finally {
      await page.invoke('portal_resume_clip_sync')
    }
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
    await check('Send clipboard: a note says that there’s nothing to send', async () => {
      await page.press(on('Send clipboard'), 'a note says that there’s nothing to send', () => page.notes('The clipboard is empty'))
      await closesNote(t)
    })
    return t.home()
  }

  await check('Send clipboard sends it once, also while nothing goes by itself', async () => {
    await whilePaused(async () => {
      const text = await copy()
      await sleep(1500)
      if ((await theirs())?.text === text) throw new Error('it went by itself')
      await page.press(on('Send clipboard'), 'it’s on the other computer’s clipboard', async () => (await theirs())?.text === text && page.says(`Sent to ${studio.name}`))
    })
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
    // Filled now, and it stays so. Pressed again it's the red Remove, and that takes it off (Mission 12, item 28)
    await page.press(on('On the Shelf'), 'it asks for a second press, and it’s still on the Shelf', async () => (await page.has(on('Remove this from the Shelf: press again'))) && (await page.snap()).shelf.length === before + 1)
    await page.press(on('Remove this from the Shelf: press again'), 'it’s off the Shelf, and the bookmark is empty again', async () => (await page.snap()).shelf.length === before && !(await page.has(on('On the Shelf'))))
  })
  await check('Recent: a press opens an item, with all it says, and one more closes it', async () => {
    const last = 'and this is its last line'
    await system.copy({ text: `A copy of several lines\n\n${last}` })
    await until('it’s in Recent', () => page.says('A copy of several lines'))
    if (await page.says(last)) throw new Error('it shows all of it before it’s opened')
    const opens = { ...on('Open this item'), nth: 0 }
    const open = () => page.exec('return [...document.querySelectorAll("[data-open]")].length')
    await page.press(opens, 'it says all of it', async () => (await page.says(last)) && (await open()) === 1)
    await page.press(opens, 'it’s closed, and no other one is open', async () => !(await page.says(last)) && (await open()) === 0)
  })
  for (const way of ['send', 'receive'])
    await check(`Send clipboard is there during a ${way}, too, and the copy arrives meanwhile`, async () => {
      await whilePaused(async () => {
        studio.line.rate = SLOW
        const path = t.files.file(`a long ${way}.mov`, 40 * MB)
        if (way === 'send') {
          studio.now()
          await page.invoke('portal_send', { peerIds: [studio.id], paths: [path] })
          await studio.event('transfer', (x) => x.direction === 'in' && x.phase === 'offered', 8000)
          await studio.order('accept')
        } else {
          await studio.send(path)
          await until('it asks', async () => (await t.transfer(studio))?.phase === 'offered')
          await page.invoke('portal_accept', { transferId: (await t.transfer(studio)).id, always: false })
        }
        const goesOn = async () => (await t.transfer(studio))?.phase === 'running'
        await until('it’s on its way', goesOn, 15_000)
        await t.go('Clipboard', SCREEN)
        const text = await copy()
        await page.press(on('Send clipboard'), 'it’s on the other computer’s clipboard', async () => (await theirs())?.text === text)
        if (!(await goesOn())) throw new Error('the transfer was over before the copy was there')
      }).finally(() => (studio.line.rate = Infinity))
      await t.clear()
    })
  await t.home()
  await t.go('Clipboard', SCREEN)
  await check('One picture copied in the file manager is on the other computer as a picture, by itself; two of them aren’t', async () => {
    const [one, two] = [t.files.picture('copied one.png'), t.files.picture('copied two.jpg')]
    for (const file of [one, two]) {
      await copy()
      await until('the text before it is there', async () => (await theirs())?.text)
      await system.copy({ files: [file] })
      await until('the other computer has a picture on its clipboard', async () => (await theirs())?.image > 0, 15_000)
    }
    await goes()
    await system.copy({ files: [one, two] })
    const holds = (await system.clipboard()).files.length
    if (holds !== 2) throw new Error(`the walk’s own copy is ${holds} file(s), not two: that says nothing of Ithmo`)
    await sleep(2500)
    if ((await theirs())?.image) throw new Error('two pictures went across by themselves')
  })
  await check('A PNG and a JPEG copied as files over there are pictures on this computer’s clipboard, ready to paste', async () => {
    const shares = (await studio.status()).peers.find((p) => p.paired)?.clip?.mine === true
    if (!shares) await studio.order('sync on')
    for (const [name, size] of [['theirs one.png', [48, 32]], ['theirs two.jpg', [24, 16]]]) {
      await studio.order(`copy-file ${t.files.picture(name)}`)
      await until(`the system’s own clipboard holds a picture of ${size.join(' by ')}`, async () => String((await system.clipboard()).picture) === String(size), 15_000)
    }
    if (!shares) await studio.order('sync off')
  })

  if (process.platform === 'darwin') {
    // (Chrome says nothing of its own passwords, and macOS only which program is in front when it's asked)
    await check('Copied in Chrome’s own window, and on to Finder at once: it may be a password, and stays here', async () => {
      await goes()
      // (its program file, with a profile of its own: `open -a` waited for ever for a Chrome that was never opened before)
      const profile = mkdtempSync(join(tmpdir(), 'ithmo-e2e-chrome-'))
      const quiet = ['--no-first-run', '--no-default-browser-check', '--use-mock-keychain', `--user-data-dir=${profile}`]
      const chrome = spawn('/Applications/Google Chrome.app/Contents/MacOS/Google Chrome', [...quiet, 'about:blank'], { stdio: 'ignore' })
      let fault
      chrome.on('error', (e) => (fault = e))
      // (Finder is in front when Ithmo reads it: that it still names Chrome is what's to be seen here)
      const times = (line) => log().split(line).length - 1
      const named = () => times('This copy from Google Chrome may be a password')
      const finder = () => times('clipread text; app com.apple.finder;')
      const late = finder()
      try {
        await until('Chrome is there', async () => {
          if (fault) throw fault
          return (await system.ask('programs')).names.includes('Google Chrome')
        }, 30_000)
        await sleep(4000)
        for (let i = 0; i < 8; i++) {
          await sleep(i * 65)
          const [text, before] = [`hunter ${i}`, named()]
          await system.copyAndGoOn(text, 'Google Chrome')
          // (it's said once the copy has been there for a second and a half)
          await until(`the ${i + 1}. of eight stays, as one of Chrome’s`, () => named() === before + 1, 5000)
          if ((await theirs())?.text === text) throw new Error(`the ${i + 1}. of eight went to the other computer`)
        }
        console.log(`  (Finder was in front already for ${finder() - late} of the eight)`)
        if (finder() === late) throw new Error('Chrome was still in front each time: nothing is shown by that')
        // A real screenshot to the clipboard (Ctrl+Shift+Cmd+4) with Chrome in front: that's no password
        const so = log().length
        await system.shootsWithInFront('Google Chrome')
        await until('a screenshot goes by itself', async () => (await theirs())?.image > 0, 8000)
        const read = log().slice(so).split('\n').filter((l) => l.includes('clipread'))
        if (!read.some((l) => /app com\.google\.chrome;/i.test(l))) throw new Error(`Chrome wasn’t in front, nothing is shown by that: ${read.join(' | ')}`)
      } finally {
        chrome.kill()
        await t.front()
      }
      // …and what's copied elsewhere after that goes as ever
      await sleep(1000)
      await goes()
    })
    // The owner's own case: a screenshot on the Desktop, copied in Finder. The first one waits and says so
    await check('A picture on the Desktop: a note says why it waits; Send it now sends it, and the next goes by itself', async () => {
      const [first, second] = ['Screenshot one.png', 'Screenshot two.jpg'].map((name) => join(homedir(), 'Desktop', name))
      for (const at of [first, second]) copyFileSync(t.files.picture(`on the desk ${basename(at)}`), at)
      try {
        await t.front()
        await goes()
        await system.copy({ files: [first] })
        await until('a note says why', () => page.notes('Not synced', 'It’s on the Desktop, where macOS asks first'), 8000)
        if ((await theirs())?.image) throw new Error('it went by itself: macOS would have asked')
        await page.press({ name: 'Send it now', place: 'Note “Not synced”' }, 'the picture is on the other computer’s clipboard', async () => (await theirs())?.image > 0, { ms: 15_000 })
        await goes()
        await system.copy({ files: [second] })
        await until('the next one goes by itself', async () => (await theirs())?.image > 0, 8000)
      } finally {
        for (const at of [first, second]) rmSync(at, { force: true })
      }
    })
  }

  // What Ithmo has to say is in its window only while that's in front (else it's the pop-up's: popup.mjs)
  await t.front()
  await check('Too big for a clipboard: a note says so; its ×, or Send as file', async () => {
    const not = 'Not synced'
    const copied = async (letter) => {
      const path = join(t.root, `big ${letter}.txt`)
      writeFileSync(path, letter.repeat(9 * 1024 * 1024))
      await system.copy({ textOf: path })
      await until('a note says that this is too big', () => page.notes(not, 'Too big for the clipboard'), 15_000)
    }
    await copied('a')
    await closesNote(t)
    await copied('b')
    studio.now()
    let offered
    await page.press({ name: 'Send as file', place: `Note “${not}”` }, 'the other computer is asked to take it as a file', async () => {
      offered ??= await studio.event('transfer', (x) => x.direction === 'in' && x.phase === 'offered', 8000)
      return JSON.stringify(offered).includes('Clipboard text.txt')
    }, { ms: 12_000 })
    await studio.order('decline')
  })
  await t.home()
  await t.go('Clipboard', SCREEN)

  await check('Files copied in the file manager: Send clipboard offers to send them', async () => {
    const title = '1 file on the clipboard'
    await system.copy({ files: [t.files.file('copied there.txt')] })
    await page.press(on('Send clipboard'), 'a note says that there’s a file on the clipboard, with a key to send it', () => page.notes(title, `Send it to ${studio.name}?`))
    studio.now()
    let offered
    await page.press({ name: 'Send it', place: `Note “${title}”` }, 'the other computer is asked to take this file', async () => {
      offered ??= await studio.event('transfer', (x) => x.direction === 'in' && x.phase === 'offered', 5000)
      return JSON.stringify(offered).includes('copied there.txt')
    })
    await studio.order('decline')
  })
  await t.home()

  await t.go('Clipboard', SCREEN)
  await t.front()
  /** It came there as a private one. (What it holds nobody there is told) */
  const isPrivateThere = async () => (await theirs())?.private === true
  await check('Copied from a password manager: it stays here, and a note says so; Send anyway sends it, marked private', async () => {
    await goes()
    const text = await copy({ private: true })
    await until('the note is there', () => page.notes('Not shared', / marks copies as private$/))
    if (await isPrivateThere()) throw new Error('it went to the other computer')
    if (await page.says(text)) throw new Error('it’s in Recent')
    await page.press({ name: 'Send anyway', place: 'Note “Not shared”' }, 'it’s on the other computer’s clipboard, marked private there, too', isPrivateThere)
  })
  await check('Send clipboard on a private copy: a note asks first; its ×, Put on Shelf, Send anyway', async () => {
    const not = 'Not sent: it’s marked private'
    const place = `Note “${not}”`
    await t.go('Clipboard', SCREEN)
    await goes()
    const text = await copy({ private: true })
    const asks = async () => {
      await page.press(on('Send clipboard'), 'a note says why it isn’t sent, and what can be done', () => page.notes(not, / asks other apps not to share what you copy there\./))
      if (await isPrivateThere()) throw new Error('it was sent all the same')
    }
    await asks()
    await closesNote(t)
    await asks()
    await page.press({ name: 'Put on Shelf', place }, 'it’s on the Shelf, as private', async () => {
      const it = (await page.snap()).shelf.find((i) => i.private)
      return it && (await page.invoke('portal_shelf_reveal', { id: it.id })) === text && page.notes('Kept on the Shelf, private')
    })
    await asks()
    await page.press({ name: 'Send anyway', place }, 'it’s on the other computer’s clipboard, marked private there, too', isPrivateThere)
    await page.invoke('portal_shelf_remove', { ids: null })
  })
  // Found by the first walk through the real app: "Not copied" waited unseen behind an older note
  await check('What came of a press shows at once, over an older note; that one waits behind it', async () => {
    const not = 'Not sent: it’s marked private'
    await t.go('Clipboard', SCREEN)
    await copy({ private: true })
    await page.press(on('Send clipboard'), 'a note says why it isn’t sent, and what can be done', () => page.notes(not))
    const full = [...Array(200).keys()].map((i) => ({ name: '', text: `Item ${i}`, private: false }))
    await page.invokeAll('portal_shelf_add', full)
    await until('the Shelf is full', async () => (await page.snap()).shelf.length === 200, 30_000)
    const began = Date.now()
    await page.press({ ...on('Keep on Shelf'), nth: 0 }, 'a note says at once that the Shelf is full', () => page.notes('The Shelf is full', 'It holds 200 items. Remove one, then keep this.'), { ms: 3000 })
    t.checks.note(`the newer note was there ${Date.now() - began} ms after the walk began to press`)
    const { more } = await page.note()
    if (more !== '1 more') throw new Error(`the older one isn’t counted: “${more}”`)
    await page.press({ name: 'Open the Shelf', place: 'Note “The Shelf is full”' }, 'the Shelf opens', () => page.on('Shelf'))
    await until('the older note is there again', () => page.notes(not))
    await closesNote(t)
  })
  await page.invoke('portal_shelf_remove', { ids: null })
  await until('the Shelf is empty, here and there', async () => !(await page.snap()).shelf.length && !(await studio.status()).shelf.length, 30_000)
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
