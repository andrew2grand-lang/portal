/* The window's own three buttons (brief §12.4), after every way the window can appear: each one is
   pressed, and the system is asked what became of the window. On Windows they're the page's; on a
   Mac the real traffic lights, pressed from outside. */
import { existsSync, readFileSync, readdirSync } from 'node:fs'
import { join } from 'node:path'
import { folders, mac, win } from '../lib/app.mjs'
import { sleep, until } from '../lib/wait.mjs'
import { arrived, MB, moving } from './common.mjs'

const LIGHTS = { Minimise: ['AXMinimizeButton'], Maximise: ['AXFullScreenButton', 'AXZoomButton'], Close: ['AXCloseButton'] }

async function press(t, name, what, happened) {
  if (win) return t.page.press({ name, place: 'Title bar' }, what, happened)
  const key = { place: 'Title bar', name, role: 'button' }
  t.ledger.saw([key], await t.page.heading())
  await t.system.light(LIGHTS[name])
  await until(`pressing “Title bar · ${name}”: ${what}`, happened)
  t.ledger.checked(key, what)
}

const minimise = (t) =>
  press(t, 'Minimise', 'the window goes to the taskbar or the Dock', async () => {
    const w = await t.system.window()
    return w.minimised && (mac || w.onTaskbar)
  })

const does = {
  async Minimise(t) {
    await minimise(t)
    await t.system.restore()
    await until('it’s back from there', () => t.shown())
  },
  async Maximise(t) {
    const before = await t.system.window()
    await press(t, 'Maximise', 'the window fills the screen', async () => {
      const w = await t.system.window()
      return w.shown && w.large && w.w > before.w
    })
    const asItWas = async () => {
      const w = await t.system.window()
      return w.shown && !w.large && Math.abs(w.w - before.w) < 4
    }
    if (win) return press(t, 'Maximise', 'pressed again, it’s as it was', asItWas)
    await sleep(1500) // (macOS takes no other order while the window grows)
    await t.system.leaveFull()
    await until('out of full screen, it’s as it was', asItWas, 15_000)
  },
  async Close(t) {
    await press(t, 'Close', 'the window goes, and Ithmo stays', async () => {
      const w = await t.system.window()
      return w && !w.shown && !w.minimised
    })
    await t.page.me()
  },
}

/** Where it is before it comes on screen */
const away = {
  closed: does.Close,
  minimised: minimise,
  behind: async () => {},
}

/** Somebody is at work in another program, whose window fills the screen */
async function elsewhere(t) {
  await t.system.elsewhere()
  await until('Ithmo hasn’t got the keyboard', async () => !(await t.system.window()).front)
}

/** Is it in front of the others? A real click on its title bar tells: what lies over it would get it. (Nobody
    asks the system for the windows on the desktop.) */
async function reached({ system }) {
  const w = await system.window()
  await system.click({ x: w.x + w.w / 2, y: w.y + 16 })
  return until('a click on it reaches it', async () => (await system.window()).front, 2000).catch(() => false)
}

/** Recent is on the Send screen only when the window is high enough for it (760 on a Mac). GitHub's
    Mac has a screen of 768 with a menu bar on it, so there these checks are made in full screen. */
export async function roomy(t, checks) {
  const small = mac && (await t.system.window()).h < 760
  if (!small) return checks()
  await t.system.light(LIGHTS.Maximise)
  await until('it fills the screen', async () => (await t.system.window()).large, 15_000)
  await sleep(1500) // (macOS takes no other order while the window grows)
  try {
    return await checks()
  } finally {
    await t.show()
    await t.system.leaveFull()
    await until('it’s out of full screen', async () => !(await t.system.window()).large, 15_000)
    await sleep(1500)
  }
}

/** What isn't on the screen, or is under the taskbar, nobody can press (the page can't see that) */
export async function allOfIt(t) {
  const { system } = t
  if (!system.room) return
  await t.check('All of the window is on the screen, above the taskbar or the Dock', async () => {
    const [w, room] = [await system.window(), await system.room()]
    const out = { left: room.x - w.x, top: room.y - w.y, right: w.x + w.w - room.x - room.w, bottom: w.y + w.h - room.y - room.h }
    const [side, most] = Object.entries(out).sort(([, a], [, b]) => b - a)[0]
    if (most > system.unseen) throw new Error(`${most - system.unseen} pixels at its ${side} can’t be seen: it’s ${w.w - 2 * system.unseen} × ${w.h - system.unseen}, and there’s room for ${room.w} × ${room.h}`)
  })
}

/** Each button, after the window came on screen this way. `appears`: how (none: it's there already);
    `from`: where it was before; `byItself`: nobody asked for it, so first of all it has to be in
    front of the others, and the keyboard where it was. */
export async function ownButtons(t, how, appears, { from = 'closed', byItself = false } = {}) {
  if (!win && !mac) return
  const { system } = t
  const comes = async () => {
    // Started once more it's shown the plain way, whatever became of it before
    await t.clear()
    await t.again()
    await until('the window is on screen', () => t.shown())
    await away[from](t)
    if (byItself) await elsewhere(t)
    await appears()
    await until(
      `the window comes on screen ${how}`,
      async () => {
        const w = await system.window()
        return w.shown && (mac || w.onTaskbar)
      },
      15_000,
    )
  }
  if (byItself)
    await t.check(`In front of the others, and the keyboard stays where it was, ${how}`, async () => {
      await comes()
      await sleep(500)
      if ((await system.window()).front) throw new Error('it took the keyboard away from the program in front')
      if (!(await reached(t))) throw new Error('it’s there, behind the other program')
    })
  for (const [name, test] of Object.entries(does))
    await t.check(`${name}, ${how}`, async () => {
      if (appears) await comes()
      // (a person can't press what's behind another window: its key on the taskbar brings it out)
      if (byItself && system.taskbar && !(await reached(t))) await system.taskbar()
      await test(t)
    })
  if (byItself) await system.closeFolders()
  await t.clear()
  await t.again()
  await until('the window is on screen', () => t.shown())
}

/** Every other way it comes on screen (§12.4) */
export async function appearing(t) {
  const { page, studio, files } = t
  const comes = (heading) => async () => {
    await studio.send(files.file('somebody knocks.txt'))
    await until('Ithmo knows of them', () => page.on(heading), 15_000)
    await sleep(500)
  }
  const offered = comes(new RegExp(`^${studio.name} wants to send you `))
  const arrived = comes('Received')
  const taken = (value) => page.invoke('portal_set_incoming', { peerId: studio.id, value })
  await ownButtons(t, 'after files were offered while it was closed', offered, { byItself: true })
  await ownButtons(t, 'after files were offered while it was minimised', offered, { from: 'minimised', byItself: true })
  await ownButtons(t, 'after files were offered while another program was in front', offered, { from: 'behind', byItself: true })
  await taken('always')
  await ownButtons(t, 'after files arrived while it was closed', arrived, { byItself: true })
  await taken('ask')
  await ownButtons(t, 'after “Send with Ithmo” while it was closed', () => t.handOver(files.file('handed over.txt')))
  await ownButtons(t, 'after Ithmo was started again while it was closed', () => t.again())
  await t.home()
}

/** Closed with its own button, if it isn't already */
export async function closeWindow(t) {
  if (await t.shown()) await does.Close(t)
}

/** The icon beside the clock (Windows) or in the menu bar (macOS), with the window closed */
export async function tray(t) {
  const { check, system } = t
  if (!system.tray) return
  const open = 'Open Ithmo'
  await ownButtons(t, `after “${open}” beside the clock`, () => system.tray(open))
  if (win)
    await check('A click on the icon beside the clock opens the window', async () => {
      await does.Close(t)
      await system.tray()
      await until('the window is on screen', () => t.shown())
    })
}

/** It opens where it was, as large as it was (§9), and never larger than the screen has room for */
export async function remembered(t) {
  const { system, check } = t
  if (!system.place) return
  const where = async () => {
    const { x, y, w, h } = await system.window()
    return { x, y, w, h }
  }
  const same = (is, was) => {
    const off = Object.keys(was).filter((k) => Math.abs(is[k] - was[k]) > 1)
    if (off.length) throw new Error(`it’s at ${JSON.stringify(is)} now, and was at ${JSON.stringify(was)}`)
  }
  const first = await where()
  await check('Moved and made another size, then quit: started again, it’s where it was, as large as it was', async () => {
    await system.place({ x: first.x - 60, y: first.y + 20, w: first.w + 90, h: first.h - 70 })
    await sleep(500)
    const was = await where()
    if (was.w === first.w || was.x === first.x) throw new Error(`it wasn’t moved: ${JSON.stringify(was)}`)
    await t.quitAndStart()
    same(await where(), was)
  })
  await check('Moved once more, and ended from one moment to the next: it’s where it was two seconds before that', async () => {
    await system.place(first)
    await sleep(3500)
    const was = await where()
    await t.crash()
    same(await where(), was)
  })
  // On Windows the screen can be made another size (GitHub's Mac has a small one as it is)
  if (win)
    await check('On a screen of 1366 × 768 it opens no larger than there’s room for, above the taskbar', async () => {
      const { w, h } = await system.ask('screen')
      try {
        await t.quitAndStart(() => system.ask('screen', { w: 1366, h: 768 }))
        const [is, room] = [await system.window(), await system.room()]
        if (is.y + is.h - system.unseen > room.y + room.h || is.y < room.y - 1) throw new Error(`it’s from ${is.y} to ${is.y + is.h - system.unseen}, and there’s room from ${room.y} to ${room.y + room.h}`)
      } finally {
        await system.ask('screen', { w, h })
        await system.place(first)
        await sleep(1000)
      }
    })
  await until('they’re connected again', async () => (await t.peer(t.studio)).online, 60_000)
  await t.home()
}

/** Quit, and the end of the session (Windows or the Mac shuts down, restarts, logs out), while something is
    being sent: the other computer hears that Ithmo is closed there, instead of a connection that breaks; and
    after the next start the rest goes by itself (Mission 12, item 5) */
export async function closing(t) {
  const { system, check, studio, files, page } = t
  if (!system.tray) return
  const film = files.file('film for the evening.mov', 40 * MB)
  const closes = (end) => async () => {
    const id = await moving(t, studio, film)
    studio.now()
    await t.endAndStart(async () => {
      await end()
      // (a connection that breaks is "reconnecting" there)
      await studio.event('transfer', (x) => x.id === id && x.shown && x.shown !== 'moving', 5000).then(({ shown }) => {
        if (!/^(asleep|closed)$/.test(shown)) throw new Error(`the other computer shows “${shown}”, and not that it’s closed there`)
      })
    })
    studio.line.rate = Infinity
    await arrived(studio, id, [film])
    await until('it says Sent', () => page.on('Sent'))
    await t.home()
  }
  await check('Quit beside the clock during a send: the other computer reads that it’s closed there, and the rest goes by itself later', closes(() => system.tray('Quit Ithmo')))
  await check('The session ends during a send: the same, and Ithmo holds nothing up', closes(async () => {
    const took = await system.endsSession()
    if (took > 1500) throw new Error(`Windows waited ${took} ms for it`)
  }))
  await until('they’re connected again', async () => (await t.peer(studio)).online, 60_000)
}

/** What's typed on the Shelf and isn't kept yet, however Ithmo ends (Mission 12, item 27): it's there again; only a
    private note isn't on this computer, and there Quit asks first, wherever it's pressed (src-tauri/src/quit.rs) */
export async function losing(t) {
  const { page, system, check, ledger } = t
  const inBox = () => page.exec('return document.querySelector("textarea")?.value ?? null')
  const box = { name: 'Text to keep', role: 'field', place: 'Shelf' }
  const lock = { name: 'Private', place: 'Shelf' }
  const types = async (words) => {
    await t.go('Shelf', 'Shelf')
    await page.fill(box, words, 'what’s typed is there', async () => (await inBox()) === words)
  }
  const comesBack = async (words) => {
    await t.go('Shelf', 'Shelf')
    await until('what was typed is in the box again', async () => (await inBox()) === words, 5000).catch(async (e) => {
      throw new Error(`${e.message}: it has ${JSON.stringify(await inBox())}`)
    })
  }
  const lines = 'Flat viewing, Saturday\n\n10.30 at the corner of Example Road.\nBring: passport'
  await check('Ended by force while something is typed: started again, it’s in the box, line breaks and all', async () => {
    await types(lines)
    await sleep(500)
    await t.crash()
    await comesBack(lines)
  })
  // (at once: the Shelf's file may not be on the drive yet, and until it is the draft still has the text)
  await check('Kept on the Shelf, and ended by force at that moment: it’s on the Shelf or in the box, never gone, and never twice', async () => {
    await page.press({ name: 'Add', place: 'Shelf' }, 'it’s kept, and the box is empty', async () => (await inBox()) === '')
    await t.crash()
    await t.go('Shelf', 'Shelf')
    await sleep(1000)
    const there = (await page.snap()).shelf.filter((i) => i.preview?.startsWith('Flat viewing, Saturday'))
    const again = await inBox()
    if (there.length + (again ? 1 : 0) !== 1 || (again && again !== lines)) throw new Error(`it’s on the Shelf ${there.length} times, and the box has “${again}”`)
    if (again) await types('')
    else await page.invoke('portal_shelf_remove', { ids: [there[0].id] })
  })
  if (!system.tray) return t.home()
  await check('Quit with a note that isn’t private: nothing is asked, and it’s there again', async () => {
    await types('Milk, eggs')
    // (at once: what was typed last is written before Ithmo ends)
    await t.quitAndStart()
    await comesBack('Milk, eggs')
    // Emptied by hand: gone for good (the next start of this part looks)
    await types('')
  })

  const words = 'violet-harbour-83'
  const its = (name) => ({ name, place: '“Quit Ithmo?”' })
  const asks = () => until('it asks before it quits', async () => (await t.shown()) && (await page.has(its('Quit anyway'))) && page.says('That loses the private note you typed on the Shelf.'), 5000)
  const stays = async () => {
    await page.key('Escape')
    await until('Esc closes the question', async () => !(await page.has(its('Quit anyway'))))
    await sleep(500)
    if (!t.running()) throw new Error('it quit all the same')
  }
  const closes = () => page.press(lock, 'the lock is closed', async () => (await page.find(lock)).on === true)
  const sealed = join(folders.data, 'draft.sealed')
  const nowhere = () => {
    const holds = [folders.data, folders.page].flatMap((dir) => filesWith(dir, words))
    if (holds.length) throw new Error(`it’s in ${holds.join(', ')}`)
    if (existsSync(sealed)) throw new Error('something typed is written down')
  }
  await check('Typed first, and locked then: what was written down of it is gone', async () => {
    await types(words)
    await until('it’s written down as long as it isn’t private', () => existsSync(sealed), 3000)
    await closes()
    await until('nothing is written down any more', () => !existsSync(sealed), 3000)
    nowhere()
  })
  if (!(await page.find(lock)).on) await closes()
  await types(words)
  await check('A private note that’s typed: no file of Ithmo’s holds a word of it', async () => {
    await sleep(1000)
    nowhere()
  })
  await check('Quit beside the clock, with a private note that isn’t kept and the window closed: it asks first; Go back', async () => {
    await closeWindow(t)
    await system.tray('Quit Ithmo')
    await asks()
    await page.press(its('Go back'), 'the note is there', async () => (await page.on('Shelf')) && (await inBox()) === words)
  })
  if (mac) {
    await check('⌘Q asks, too', async () => {
      await system.quitByKeys()
      await asks()
      await stays()
    })
    await check('Quit in the menu of its icon in the Dock asks, too', async () => {
      await system.quitInTheDock()
      await asks()
      await stays()
    })
  }
  await check('Quit anyway ends it; started again, nothing of the private note is there, nor of the one that was emptied', async () => {
    await t.endAndStart(async () => {
      await system.tray('Quit Ithmo')
      await asks()
      const key = await page.find(its('Quit anyway'))
      // (it's gone before the driver has its answer)
      await page.tidy(key).catch(() => {})
      await until('it isn’t running any more', () => !t.running(), 15_000)
      ledger.checked(key, 'Ithmo ends')
    })
    await t.go('Shelf', 'Shelf')
    await sleep(1000)
    if (await inBox()) throw new Error(`the box has “${await inBox()}”`)
  })
  await until('they’re connected again', async () => (await t.peer(t.studio)).online, 60_000)
  await t.home()
}

/** Which files under this folder have these words in them? (Those that somebody holds open can't be read) */
function filesWith(dir, words) {
  const looks = [Buffer.from(words), Buffer.from(words, 'utf16le')]
  const all = existsSync(dir) ? readdirSync(dir, { recursive: true, withFileTypes: true }) : []
  return all.filter((e) => e.isFile()).map((e) => join(e.parentPath, e.name)).filter((path) => {
    try {
      const has = readFileSync(path)
      return looks.some((l) => has.includes(l))
    } catch {
      return false
    }
  })
}

/** The last thing of all: only this ends it (after × it goes on beside the clock) */
export async function quitting(t) {
  if (!t.system.tray) return
  await t.check('Beside the clock: Quit Ithmo really ends it', async () => {
    if (!t.running()) throw new Error('it isn’t running any more as it is')
    await t.system.tray('Quit Ithmo')
    await until('it isn’t running any more', () => !t.running(), 15_000)
  })
}
