/* Ithmo's pop-up over the desktop (§7.1), on Windows and macOS: every message that can be caused for
   real, while somebody types in another program. It's pointed at and pressed with the real mouse, where
   Ithmo says it stands. All along, what's typed has to arrive in the other program,
   and Ithmo mustn't come forward unless a key that says so is pressed. */
import { existsSync, mkdirSync, readdirSync, renameSync, rmSync, statSync, writeFileSync } from 'node:fs'
import { basename, join } from 'node:path'
import { win } from '../lib/app.mjs'
import { desk, middle } from '../lib/desk.mjs'
import { same } from '../lib/files.mjs'
import { sleep, until } from '../lib/wait.mjs'
import { clipped, shown, SLOW } from './common.mjs'
import { closeWindow } from './window.mjs'

/** So far above whatever is at the bottom of the screen (Mission 12, item 25; `ABOVE` in src-tauri/src/popup/place.rs) */
const ABOVE = 60
/** So soon after what it's about it has to be on screen (ms) */
const SOON = 400
/** …but for what arrived or was sent, while Ithmo's window can be seen: its bar has two seconds to fill, and
    the pop-up waits for that (Mission 12, item 39; `BAR` in src-tauri/src/popup/mod.rs) */
const BAR = 2200
const fits = (want, got) => (want instanceof RegExp ? want.test(got) : want === got)

/** The desktop, and how a message on it is looked at and pressed. `end` puts everything back */
export async function over(t) {
  const { page, studio, system, ledger, pictures } = t
  const d = await desk(t)
  const shots = join(pictures, 'pop-up')
  mkdirSync(shots, { recursive: true })
  const set = (patch) => page.invoke('portal_save_settings', { patch })
  /** How Ithmo looks at the moment. (The pop-up is always dark: Mission 12, item 38) */
  let dark = false
  const took = {}

  /** The place beside its keys that opens Ithmo */
  const CARD = '(beside its keys)'
  /** For the books: whatever arrived, its keys are the same ones; and × and what's beside the keys are on every message */
  const key = (title, name) => ({ place: ['Close', CARD].includes(name) ? 'Pop-up over the desktop' : `Pop-up over the desktop, “${title.replace(/^.+ arrived$/, '… arrived')}”`, name, role: 'button' })

  /** What this one is about, where the same title comes up more than once */
  let about = ''
  const shot = async (pop, how) => {
    const at = middle(pop.box)
    const piece = { x: at.x - 330 * pop.scale, y: pop.box.y + pop.box.h - 110 * pop.scale, w: 660 * pop.scale, h: 150 * pop.scale }
    await system.picture(join(shots, `${`${pop.title}${about}`.replace(/[^\p{L}\p{N} .,-]+/gu, '')}, ${how}, Ithmo ${dark ? 'dark' : 'light'}.png`), piece)
  }
  /** The screen and what's at its bottom, looked at before a message comes: some stay for two seconds only */
  let ground
  const lookAround = async () => (ground = { screen: await d.screen(), floor: await d.floor() })
  /** Its lower edge 60 above what's at the bottom, in the middle of the screen */
  const stands = async (pop, floor = ground.floor) => {
    const [screen, foot] = [ground.screen, floor]
    const is = { edge: pop.box.y + pop.box.h, middle: middle(pop.box).x }
    const should = { edge: foot - ABOVE * pop.scale, middle: screen.x + screen.w / 2 }
    for (const what of ['edge', 'middle']) if (Math.abs(is[what] - should[what]) > 1.5) throw new Error(`its ${what === 'edge' ? 'lower edge' : 'middle'} is at ${is[what]}, not at ${should[what]} (${ABOVE} above ${foot}, on a screen of ${screen.w} × ${screen.h})`)
    return true
  }
  /** Pop-ups that went as soon as they had come; and when one was on screen last */
  const flashes = []
  let lastSeen = Date.now()
  const gone = (ms = 15_000) =>
    until('no pop-up is on screen', async () => {
      if (!(await d.window())) return true
      lastSeen = Date.now()
      return false
    }, ms)

  /** `cause` is done, and says when what it's about happened (else: when it began). Then this comes up, small */
  const comes = async (title, cause, { soon } = {}) => {
    const { screen } = await lookAround()
    await d.move({ x: screen.x + 90, y: screen.y + 260 })
    let [began, since, looks, pop] = [0, 0, [], null]
    const comesUp = () =>
      until(`the pop-up “${title}” is on screen`, async () => {
        d.last = null
        const p = await d.pop()
        const saw = p ? `“${p.title}” ${p.there.toFixed(2)}` : d.last ? JSON.stringify(d.last) : 'nothing'
        if (looks.at(-1)?.saw !== saw) looks.push({ saw, at: Date.now() - began })
        if (p && !fits(title, p.title)) throw new Error(`it says “${p.title}”`)
        if (saw === 'nothing' && looks.some((l) => l.saw !== 'nothing')) return 'gone'
        return p?.there > 0.98 && p
      }, 15_000).catch(async (e) => {
        throw new Error(`${e.message}; what was seen: ${looks.slice(-12).map((l) => `after ${l.at} ms ${l.saw}`).join(', ')}; now: ${await d.whatever()}`)
      })
    for (let times = 1; !pop; times++) {
      looks = []
      began = Date.now()
      since = (await cause()) ?? began
      const came = await comesUp()
      if (came !== 'gone') {
        pop = came
        break
      }
      // It came, and was gone again before anybody could read it. That's told at the end (`flashes`), and
      // it's caused once more, for all the rest there is to see about it
      const first = looks.find((l) => l.saw !== 'nothing').at
      const stayed = looks.at(-1).at - first
      if (stayed < 1200) flashes.push(`“${title}” was gone again within ${stayed} ms; the pop-up before it was ${((began + first - lastSeen) / 1000).toFixed(1)} s ago`)
      lastSeen = Date.now()
      if (times === 3) throw new Error(`it’s gone again as soon as it has come, three times: ${flashes.slice(-3).join('; ')}`)
    }
    const seen = Date.now()
    if (pop.open || pop.grown > 0.01) throw new Error('it’s open, and nobody pointed at it')
    await stands(pop)
    await shot(pop, 'small')
    const [frame] = (await d.frames(title, began)).filter((f) => f.there >= 0.5)
    if (frame) {
      const ms = Math.round(frame.at - since)
      ;(took[ledger.plain(pop.title)] ??= []).push(ms)
      const most = SOON + (Number.isInteger(soon) ? soon : 0)
      if (soon && ms > most) throw new Error(`it was on screen ${ms} ms after what it’s about, not within ${most}`)
    } else t.checks.note(`the first pop-up since the start, “${pop.title}”, was there ${seen - since} ms after what it’s about at the latest (its window is made then)`)
    await d.film()
    return pop
  }
  /** Pointed at, it opens where it stands: with this line, and these keys */
  const opens = async ({ title }, line, keys) => {
    const since = Date.now()
    await d.move(middle((await d.pop()).box))
    const pop = await until('pointed at, it opens', async () => {
      const p = await d.pop()
      return p?.open && p.grown > 0.99 && p
    }, 5000)
    if (!fits(line, pop.line)) throw new Error(`open, it adds “${pop.line}”`)
    const names = pop.keys.map((k) => k.name)
    if (String(names) !== String(keys)) throw new Error(`its keys are ${names.join(', ') || 'none'}, not ${keys.join(', ')}`)
    ledger.saw([...names, CARD].map((name) => key(title, name)), 'the desktop')
    if (!pop.dark) throw new Error(`it’s light (Ithmo is ${dark ? 'dark' : 'light'})`)
    await stands(pop)
    // (nobody presses a key they haven't read: for its first moments nothing on it takes a click)
    await sleep(500)
    await shot(pop, 'open')
    const film = (await d.frames(title, since)).filter((f) => f.there > 0.99)
    for (const what of ['edge', 'middle']) {
      const at = film.map((f) => f[what])
      if (Math.max(...at) - Math.min(...at) > 1) throw new Error(`while it opened its ${what === 'edge' ? 'lower edge' : 'middle'} moved by ${(Math.max(...at) - Math.min(...at)).toFixed(1)} px, over ${film.length} frames`)
    }
    return pop
  }
  /** One real click on it, and what it should do. (CARD: beside its keys) */
  const presses = async (pop, name, what, happened, ms = 15_000) => {
    const at = name === CARD ? { x: pop.box.x + 70 * pop.scale, y: middle(pop.box).y } : middle(pop.keys.find((k) => k.name === name))
    ledger.tried(key(pop.title, name))
    await d.click(at)
    await until(`one click on “${name}” of the pop-up “${pop.title}”: ${what}`, happened, ms)
    ledger.checked(key(pop.title, name), what)
  }
  /** What a key says opens Ithmo does so, and only then */
  const forward = async (pop, name, what, there) => {
    await d.undisturbed()
    await d.rests()
    await presses(pop, name, `Ithmo comes in front, at ${what}`, async () => (await system.window()).front && there())
    await gone()
  }
  const closes = async (pop) => {
    await presses(pop, 'Close', 'it goes', async () => !(await d.window()))
  }

  /** One message, from its cause to what's done about it: `then` */
  const says = (title, { night = false, of = '', line, keys = [], cause, soon, then }) =>
    t.check(`Pop-up, Ithmo ${night ? 'dark' : 'light'}: “${title}”${of && `, ${of}`}`, async () => {
      about = of && `, ${of}`
      if (dark !== night) await set({ appearance: night ? 'dark' : 'light' })
      dark = night
      try {
        await gone()
        await d.works()
        const pop = await opens(await comes(title, cause, { soon }), line, keys)
        await d.undisturbed()
        await then(pop)
      } finally {
        about = ''
        await d.rests()
        await t.clear()
      }
    })

  await set({ bringForward: false, appearance: 'light' })
  // (the Dock is hidden in the rest of the walk, for the room it takes)
  if (!win) await system.hides(false)
  return {
    ...{ d, set, says, comes, opens, presses, forward, closes, gone, lookAround, stands, took, flashes, CARD },
    async end() {
      await d.close()
      await set({ bringForward: true, appearance: 'system' })
      if (!win) await system.hides(true)
      await studio.order('incoming ask')
      await t.home()
    },
  }
}

export async function popup(t) {
  const { page, check, studio, files, system, received: arrivals } = t
  // (nobody's Ithmo runs on Linux, and its pop-up has no window there)
  if (!system.picker) return
  await t.home()
  const o = await over(t)
  const { d, says, presses, forward, closes, set } = o
  const taken = (value) => page.invoke('portal_set_incoming', { peerId: studio.id, value })
  const here = (name) => join(arrivals, name)
  const theirs = async () => (await studio.status()).clipboard
  const isPrivateThere = async () => (await theirs())?.private === true
  let n = 0
  const text = () => `Said over the desktop ${++n}`

  /** The shortcut, wherever the keyboard is. (Meanwhile nobody types: they'd be other shortcuts) */
  const shortcut = async (what) => {
    await system.copy(what)
    await sleep(900)
    await d.rests()
    const at = Date.now()
    await system.shortcut()
    await d.types()
    return at
  }
  const privately = async () => {
    await system.copy({ text: text(), private: true })
    return Date.now()
  }
  /** They arrive, and nobody was asked: when the last of them was put in its place */
  const arrives = async (...paths) => {
    // (when it's caused a second time, the names are to be free again)
    for (const p of paths) rmSync(here(basename(p)), { force: true, recursive: true })
    await studio.send(...paths)
    await studio.event('transfer', (x) => x.direction === 'out' && x.phase === 'done', 30_000)
    // (more than fifty are in a folder of their own: Mission 12, item 15)
    const inside = (name) => [here(name), ...readdirSync(arrivals).map((folder) => join(arrivals, folder, name))]
    return Math.max(...paths.map((p) => statSync(inside(basename(p)).find((at) => existsSync(at)) ?? here(basename(p))).ctimeMs))
  }
  const asked = async (path) => {
    const at = Date.now()
    await studio.send(path)
    return at
  }
  /** Sent from here, and there: when the other computer had all of it */
  const sends = async (path) => {
    await page.invoke('portal_send', { peerIds: [studio.id], paths: [path] })
    await studio.event('transfer', (x) => x.direction === 'in' && x.phase === 'done', 30_000)
    return Date.now()
  }
  const seconds = (n) => sleep(n * 1000)

  // ---- What's copied -----------------------------------------------------------
  await system.copy({ text: text() })
  const app = / marks copies as private$/
  await says('Not shared', {
    ...{ line: app, keys: ['Send anyway', 'Close'], cause: privately },
    then: async (pop) => {
      await presses(pop, 'Send anyway', 'it’s on the other computer’s clipboard, marked private there, too', isPrivateThere)
      await d.undisturbed()
    },
  })
  const sent = async () => shortcut({ text: text() })
  await says('Clipboard sent', {
    ...{ line: `To ${studio.name}`, cause: sent },
    then: async () => {
      const screen = await d.screen()
      await d.move({ x: screen.x + 90, y: screen.y + 260 })
      await o.gone(4000)
      await d.undisturbed()
    },
  })
  await says('Clipboard sent', { night: true, line: `To ${studio.name}`, cause: sent, then: (pop) => forward(pop, o.CARD, 'Clipboard', () => page.on('Copy here, paste there')) })
  await says('Clipboard not sent', {
    ...{ of: 'a private copy', line: app, keys: ['Send anyway', 'Close'], cause: () => shortcut({ text: text(), private: true }) },
    then: async (pop) => {
      await presses(pop, 'Send anyway', 'it’s on the other computer’s clipboard, marked private there, too', isPrivateThere)
      await d.undisturbed()
    },
  })
  studio.line.cut()
  await until('Ithmo knows that nobody’s there', async () => !(await t.peer(studio)).online, 60_000)
  const awayLine = `${studio.name} isn’t connected right now`
  let last
  await says('Clipboard not sent', {
    ...{ of: 'nobody there', line: awayLine, keys: ['Put on Shelf', 'Close'], cause: () => shortcut({ text: (last = text()) }) },
    then: async (pop) => {
      await presses(pop, 'Put on Shelf', 'it’s on the Shelf, and it says so', async () => (await page.snap()).shelf.some((i) => i.preview === last) && (await d.pop())?.title === 'On the Shelf')
      await d.undisturbed()
    },
  })
  await says('Clipboard not sent', { night: true, of: 'nobody there', line: awayLine, keys: ['Put on Shelf', 'Close'], cause: () => shortcut({ text: text() }), then: async (pop) => (await closes(pop), d.undisturbed()) })
  // The Shelf is full, and the other computer has one more
  await page.invokeAll('portal_shelf_add', [...Array(200 - (await page.snap()).shelf.length).keys()].map((i) => ({ name: '', text: `Kept ${i}`, private: false })))
  await says('Shelf full', {
    ...{ line: `Items from ${studio.name} weren’t kept`, keys: ['Open', 'Close'] },
    cause: async () => {
      await studio.order('shelf One too many')
      studio.line.heal()
    },
    then: (pop) => forward(pop, 'Open', 'the Shelf', () => page.on('Shelf')),
  })
  studio.line.heal()
  await until('they’re connected again', async () => (await t.peer(studio)).online, 60_000)
  await page.invoke('portal_shelf_remove', { ids: null })
  // Too big to go by itself
  const large = async () => {
    const path = join(t.root, `large ${++n}.txt`)
    writeFileSync(path, String(n % 10).repeat(9 * 1024 * 1024))
    await system.copy({ textOf: path })
    return Date.now()
  }
  for (const night of [false, true])
    await says('Not synced', {
      ...{ night, line: 'Too big for the clipboard', keys: ['Send as file', 'Close'], cause: large },
      then: async (pop) => {
        if (night) await closes(pop)
        else {
          let offered
          await presses(pop, 'Send as file', 'the other computer is asked to take it as a file', async () => {
            offered ??= await studio.event('transfer', (x) => x.direction === 'in' && x.phase === 'offered', 5000)
            return JSON.stringify(offered).includes('Clipboard text.txt')
          })
        }
        await d.undisturbed()
      },
    })

  // ---- What arrives -----------------------------------------------------------
  await taken('always')
  const from = `From ${studio.name} · in ${basename(arrivals)}`
  await says('leaflet.pdf arrived', {
    ...{ line: from, keys: ['Copy', 'Show'], soon: BAR, cause: () => arrives(files.file('leaflet.pdf', 3000)) },
    then: async () => {
      // Ten pixels beside it is the other program, small and open
      const { clicks } = await d.status()
      const beside = (b) => [[b.x - 10, b.y + b.h / 2], [b.x + b.w + 10, b.y + b.h / 2], [b.x + b.w / 2, b.y - 10]].map(([x, y]) => ({ x: Math.round(x), y: Math.round(y) }))
      const screen = await d.screen()
      for (const how of ['open', 'small']) {
        if (how === 'small') {
          await d.move({ x: screen.x + 90, y: screen.y + 260 })
          await until('left alone, it’s small again', async () => {
            const p = await d.pop()
            return p && !p.open && p.grown < 0.01
          }, 3000)
        }
        const now = await d.pop()
        for (const at of beside(now.box)) await d.click(at)
        const all = (await until(`three clicks beside it arrive in the other program (${how})`, async () => {
          const { clicks: now } = await d.status()
          return now.length >= clicks.length + 3 && now
        }, 3000)).slice(-3)
        for (const [i, at] of beside(now.box).entries()) if (Math.abs(all[i][0] - at.x) > 1 || Math.abs(all[i][1] - at.y) > 1) throw new Error(`the click at ${at.x}, ${at.y} came at ${all[i]}`)
        clicks.push(...all)
      }
      await d.undisturbed()
    },
  })
  await says('letter.pdf arrived', {
    ...{ line: from, keys: ['Copy', 'Show'], soon: BAR, cause: () => arrives(files.file('letter.pdf', 3000)) },
    then: async (pop) => {
      await presses(pop, 'Copy', 'the clipboard holds this file, where it was saved', () => clipped(t, [here('letter.pdf')]))
      await d.undisturbed()
    },
  })
  await says('3 photos arrived', {
    ...{ night: true, line: from, keys: ['Copy', 'Show'], soon: BAR, cause: () => arrives(...['north.jpg', 'east.jpg', 'south.jpg'].map((name, i) => files.file(name, 4000 + i))) },
    then: async (pop) => {
      await d.undisturbed()
      await d.rests()
      await presses(pop, 'Show', `${system.name} opens, with one of them selected`, async () => {
        if ((await system.selected()).some((p) => /(north|east|south)\.jpg$/.test(p))) return true
        // (the first time File Explorer shows a folder it can leave out the selection: common.mjs)
        return win && !shown.has(arrivals) && (await system.folders()).some((f) => f.path === arrivals)
      }, 20_000)
      shown.add(arrivals)
      if ((await system.window()).front) throw new Error('Ithmo came forward, too')
      await system.closeFolders()
    },
  })
  const sheets = (what) => [...Array(51).keys()].map((i) => files.file(`${what} ${String(i + 1).padStart(2, '0')}.txt`, 100 + i))
  // More than fifty are in one folder by themselves, or loose, and nothing is asked here (Mission 12 §15)
  for (const [night, what, many] of [
    [false, 'sheet', 'folder'],
    [true, 'page of it', 'loose'],
  ]) {
    const paths = sheets(what)
    await page.invoke('portal_save_settings', { patch: { many } })
    await says('51 files arrived', {
      ...{ night, line: many === 'folder' ? `From ${studio.name} · in one folder in ${basename(arrivals)}` : from, keys: ['Copy', 'Show'], soon: BAR, cause: () => arrives(...paths) },
      then: async (pop) => {
        const { savedTo } = (await t.transfer(studio)).result
        if ((savedTo !== arrivals) !== (many === 'folder') || !paths.every((p) => same(p, join(savedTo, basename(p))))) throw new Error(`they’re in ${savedTo}`)
        await presses(pop, 'Copy', many === 'folder' ? 'the clipboard holds their folder' : 'the clipboard holds all of them', () => clipped(t, many === 'folder' ? [savedTo] : paths.map((p) => here(basename(p)))))
        await d.undisturbed()
      },
    })
  }
  await page.invoke('portal_save_settings', { patch: { many: 'folder' } })
  await says('minutes of it.pdf arrived', {
    ...{ line: from, keys: ['Copy', 'Show'], cause: () => arrives(files.file('minutes of it.pdf', 3000)) },
    then: async (pop) => {
      renameSync(here('minutes of it.pdf'), join(t.root, 'moved while the pop-up showed.pdf'))
      await presses(pop, 'Copy', 'it says that it isn’t there any more', async () => (await d.pop())?.title === 'Not copied')
      const not = await o.opens(await d.pop(), `It isn’t in ${basename(arrivals)} any more`, ['Open', 'Close'])
      await forward(not, 'Open', 'the Send screen', () => page.on('Received'))
    },
  })
  // "Arrived" waits until the bar in the window is full. Whoever has put the delivery away by then isn't told of it: it
  // came up all the same, and was gone after 0.16 s, in three walks out of three (27 December)
  await t.check('Put away before its bar is full: no pop-up comes for it any more', async () => {
    try {
      await o.gone()
      await d.works()
      await studio.send(files.file('put away at once.txt', 2000))
      await studio.event('transfer', (x) => x.direction === 'out' && x.phase === 'done', 30_000)
      await t.clear()
      for (const since = Date.now(); Date.now() - since < 3500; await sleep(30))
        if (await d.window()) throw new Error(`a pop-up came ${Date.now() - since} ms after it was put away: ${JSON.stringify(await d.whatever())}`)
    } finally {
      await d.rests()
    }
  })

  // …and one that's put away by nobody is told, though the next from the same computer has taken its place on the
  // list by then (the review of the whole)
  await t.check('The next one begins before its bar is full: it’s said all the same, and its keys still find it', async () => {
    try {
      await o.gone()
      await d.works()
      const first = files.file('first of two.pdf', 3000)
      const pop = await o.comes('first of two.pdf arrived', async () => {
        const at = await arrives(first)
        studio.line.rate = SLOW
        await studio.send(files.file('second of two.bin', 30_000_000))
        await until('the second one is on its way', async () => (await t.transfer(studio))?.phase === 'running', 5000)
        return at
      }, { soon: BAR })
      await o.presses(await o.opens(pop, from, ['Copy', 'Show']), 'Copy', 'the clipboard holds the first one', () => clipped(t, [here('first of two.pdf')]))
    } finally {
      studio.line.rate = Infinity
      await d.rests()
      await t.clear()
    }
  })

  // ---- What was sent, and both ways at once (Mission 12, items 11 and 39) ----------------
  await studio.order('incoming always')
  for (const [night, name] of [[false, 'brochure.pdf'], [true, 'price list.pdf']])
    await says(`${name} sent`, {
      ...{ night, line: `To ${studio.name}`, soon: BAR, cause: () => sends(files.file(name, 3000)) },
      then: async () => {
        const screen = await d.screen()
        await d.move({ x: screen.x + 90, y: screen.y + 260 })
        await o.gone(9000)
        await d.undisturbed()
      },
    })
  await check('With Ithmo in front its own screen says what was sent and what arrived: no pop-up', async () => {
    await o.gone()
    await d.rests()
    await t.show()
    await t.front()
    for (const [words, happens] of [['Sent', () => sends(files.file('sent in front.pdf', 3000))], ['Received', () => arrives(files.file('arrived in front.pdf', 3000))]]) {
      await happens()
      await until(`Ithmo says “${words}”`, () => page.on(words), 10_000)
      await seconds(3)
      if (await d.window()) throw new Error(`the pop-up says “${(await d.pop())?.title}”, too`)
      if (await page.says(/ sent to /)) throw new Error('its foot says it, too')
      await t.clear()
    }
    // (while another page is open its foot says it)
    await t.go('Clipboard', 'Copy here, paste there')
    await sends(files.file('sent meanwhile.pdf', 3000))
    await until('the foot says that it’s sent', () => page.says(`sent meanwhile.pdf sent to ${studio.name}`), 5000)
    if (await d.window()) throw new Error(`the pop-up says “${(await d.pop())?.title}”, too`)
    // …and that one was declined is a note there, with the way to its screen. (It was said nowhere: the review of the
    // whole.) Seen on that screen it isn't said again on the next page
    await t.clear()
    studio.now()
    await studio.order('incoming ask')
    await page.invoke('portal_send', { peerIds: [studio.id], paths: [files.file('declined meanwhile.pdf', 3000)] })
    await studio.event('transfer', (x) => x.direction === 'in' && x.phase === 'offered', 8000)
    await studio.order('decline')
    await until('a note says so', () => page.notes('Transfer stopped', `${studio.name} declined, so nothing was sent`), 5000)
    if (await d.window()) throw new Error(`the pop-up says “${(await d.pop())?.title}”, too`)
    await page.press({ name: 'Open', place: 'Note “Transfer stopped”' }, 'the Send screen says it, and no note', async () => (await page.says(/declined/)) && !(await page.has({ name: 'Open', place: 'Note “Transfer stopped”' })))
    await t.go('Clipboard', 'Copy here, paste there')
    await sleep(700)
    if (await page.has({ name: 'Open', place: 'Note “Transfer stopped”' })) throw new Error('it’s said once more')
    await studio.order('incoming always')
    await t.home()
    await t.clear()
  })
  await check('Its window closed, and “Bring Ithmo forward” on: the pop-up and the window, both, and the window shows Received', async () => {
    await set({ bringForward: true })
    try {
      await closeWindow(t)
      await d.works()
      await o.comes('both ways.pdf arrived', () => arrives(files.file('both ways.pdf', 3000)), { soon: true })
      // (that it's done comes a moment behind the news of it; its bar would take two seconds)
      await until('the window shows Received, and no bar', () => page.on('Received'), 1000)
      await until('the window came, too', () => t.shown(), 5000)
      await d.undisturbed()
    } finally {
      await set({ bringForward: false })
    }
  })
  await d.rests()
  await t.clear()
  await check('Its window closed, and the pop-up pressed as soon as it’s there: the first thing the window shows is Received', async () => {
    await o.gone()
    await closeWindow(t)
    await d.works()
    const pop = await o.comes('one megabyte.bin arrived', () => arrives(files.file('one megabyte.bin', 1_000_000)), { soon: true })
    // (its page is there all the time, though nobody sees it: what it is now is what the window shows first)
    await until('its page shows Received, and no bar', () => page.on('Received'), 1000)
    await o.forward(await o.opens(pop, from, ['Copy', 'Show']), o.CARD, 'Received', () => page.on('Received'))
  })
  await t.show()
  await d.rests()
  await t.clear()
  await studio.order('incoming ask')

  // ---- Somebody asks, and what stops ----------------------------------------------
  await taken('ask')
  const wants = `${studio.name} wants to send`
  const question = (night, of, name, then, before = async () => {}) => {
    const path = files.file(`question ${++n}.txt`, 2000)
    return before().then(() => says(wants, { night, of, line: new RegExp(`^${basename(path)}, `), keys: ['Decline', 'Accept'], soon: true, cause: () => asked(path), then: (pop) => then(pop, basename(path), name) }))
  }
  await question(false, 'and Decline', 'Decline', async (pop, _, name) => {
    await presses(pop, name, 'nothing comes, and the other computer is told', () => studio.event('transfer', (x) => x.phase === 'declined', 5000))
    await d.undisturbed()
  })
  await question(true, 'and Accept', 'Accept', async (pop, file, name) => {
    await presses(pop, name, 'the file is here', () => existsSync(here(file)))
    await d.undisturbed()
  })
  await question(false, 'and Ithmo is behind', o.CARD, (pop) => forward(pop, o.CARD, 'the question', () => page.on(new RegExp(`^${studio.name} wants to send you `))))
  await question(false, 'and Ithmo is closed', o.CARD, async (pop, _, name) => {
    await d.undisturbed()
    await d.rests()
    await presses(pop, name, 'with Ithmo’s window closed, the small window with the question opens', async () => (await page.driver.enter('accept')) && page.driver.enter('main'))
    await studio.order('cancel')
    await until('the small window is closed', async () => !(await page.driver.enter('accept'))).finally(() => page.driver.enter('main'))
  }, () => closeWindow(t))
  await t.show()
  for (const night of [false, true])
    await says('Transfer stopped', {
      ...{ night, line: `${studio.name} declined, so nothing was sent`, keys: ['Open', 'Close'] },
      cause: async () => {
        await page.invoke('portal_send', { peerIds: [studio.id], paths: [files.file(`unwanted ${++n}.txt`)] })
        await studio.event('transfer', (x) => x.direction === 'in' && x.phase === 'offered', 5000)
        const at = Date.now()
        await studio.order('decline')
        return at
      },
      then: (pop) => (night ? closes(pop).then(d.undisturbed) : forward(pop, 'Open', 'what became of it', () => page.on(`${studio.name} declined`))),
    })

  // Something asks all of Ithmo's windows to close (taskkill, "End task"), and Ithmo goes on
  if (win) {
    await check('Every window of Ithmo was asked to close: the pop-up still comes', async () => {
      await taken('always')
      try {
        const [{ id }] = (await system.ask('ithmos')).all
        await system.ask('ask to close', { of: id })
        await until('its window is closed', async () => !(await t.shown()))
        await d.works()
        await o.comes('after all that.pdf arrived', () => arrives(files.file('after all that.pdf', 3000)), { soon: true })
      } finally {
        await taken('ask')
      }
    })
    await t.show()
    await t.clear()
    await o.gone()
    await d.rests()
  }

  // ---- The off switch -------------------------------------------------------------
  await check('Pop-ups turned off: only the two questions still show', async () => {
    await set({ showPopups: false })
    await o.gone()
    await d.works()
    await sent()
    await sleep(2000)
    await studio.order('incoming always')
    await sends(files.file('sent and not said.txt', 500))
    await studio.order('incoming ask')
    await sleep(3000)
    if (await d.window()) throw new Error(`it shows “${(await d.pop())?.title}”`)
    const pop = await o.comes(wants, () => asked(files.file('question all the same.txt')))
    await d.undisturbed()
    await presses(await o.opens(pop, /^question all the same\.txt, /, ['Decline', 'Accept']), 'Decline', 'nothing comes, and the other computer is told', () => studio.event('transfer', (x) => x.phase === 'declined', 5000))
  })
  await set({ showPopups: true })
  await d.rests()
  await t.clear()

  // ---- With the taskbar or the Dock hidden ------------------------------------------
  await check(`With the ${win ? 'taskbar' : 'Dock'} hidden it stands above the screen’s edge, and rides up and down with it`, async () => {
    await system.hides(true)
    await sleep(2500)
    await o.gone()
    await d.works()
    const screen = await d.screen()
    const bottom = screen.y + screen.h
    await o.comes(wants, () => asked(files.file('question from below.txt')))
    await o.stands(await d.pop(), bottom)
    await d.move({ x: screen.x + 300, y: bottom - 1 })
    const top = await until(`the ${win ? 'taskbar' : 'Dock'} comes out`, async () => {
      const top = await system.bar()
      return top < bottom - 20 && top
    }, 5000)
    await sleep(700)
    const [now, bar] = [await d.pop(), await system.bar()]
    const above = bar - (now.box.y + now.box.h)
    t.checks.note(`the ${win ? 'taskbar' : 'Dock'} is out, its upper edge at ${bar} (first seen at ${top}): the pop-up’s lower edge is ${above.toFixed(1)} above it`)
    // (A Dock with many programs in it makes its icons smaller than they're set to be, and nobody hears of that: on
    // GitHub's small screen it was 8 points lower than Ithmo reckons, and 10 with one program more. Never too near)
    const [near, far] = win ? [2, 2] : [8, 20]
    const off = above - ABOVE * now.scale
    if (off < -near || off > far) throw new Error(`it’s ${above.toFixed(1)} above it, not ${ABOVE}`)
    await d.move({ x: screen.x + 300, y: screen.y + 300 })
    await until('it’s down again, above the screen’s edge', async () => o.stands(await d.pop(), bottom), 6000)
    await d.undisturbed()
  })
  await system.hides(false)
  if (win) await until('the taskbar is out again', async () => (await d.floor()) === (await system.bar()), 10_000).catch((e) => t.checks.note(e.message))
  await d.rests()
  await t.clear()

  // ---- Many -----------------------------------------------------------------------
  await check('Two hundred in a row: the last one shows, and Ithmo runs on as before', async () => {
    await taken('always')
    await o.gone()
    await d.works()
    const began = Date.now()
    for (let i = 1; i <= 200; i++) await arrives(files.file(`small ${i}.txt`, 200))
    const seconds = Math.round((Date.now() - began) / 1000)
    const pop = await until('the last one is on screen', async () => {
      const p = await d.pop()
      return p?.title === 'small 200.txt arrived' && p.there > 0.98 && p
    }, 5000)
    // (when the one before it came the taskbar was hidden)
    await o.lookAround()
    await o.stands(pop)
    if (!t.running() || !(await page.me())?.id) throw new Error('Ithmo doesn’t answer any more')
    await presses(await o.opens(pop, from, ['Copy', 'Show']), 'Copy', 'the clipboard holds this file, where it was saved', () => clipped(t, [here('small 200.txt')]))
    await d.undisturbed()
    t.checks.note(`two hundred deliveries, each with a pop-up of its own, in ${seconds} s`)
  })
  await d.rests()
  await t.clear()
  await says('Not shared', { night: true, line: app, keys: ['Send anyway', 'Close'], cause: privately, then: async (pop) => (await closes(pop), d.undisturbed()) })

  await taken('ask')
  await check('A pop-up stays its time, however long ago the one before it was', async () => {
    if (o.flashes.length) throw new Error(`${o.flashes.length} were gone again at once: ${o.flashes.join('; ')}`)
  })
  for (const [title, all] of Object.entries(o.took)) t.checks.note(`“${title}” was on screen after ${all.join(', ')} ms`)
  await o.end()
}
