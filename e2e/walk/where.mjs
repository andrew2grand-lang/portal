/* Where a delivery is, and where the next ones go (§4.5, §8.2). Received asks two things at most, and
   nothing waits for an answer: what's pressed happens at once. So after each press the drive is looked
   at: is everything really in the folder the screen names, as it came, and nowhere else? And what Copy
   had put on the clipboard has to be found there, too. */
import { appendFileSync, existsSync, mkdirSync, readFileSync, renameSync, unlinkSync } from 'node:fs'
import { basename, dirname, join } from 'node:path'
import { holds, same } from '../lib/files.mjs'
import { until } from '../lib/wait.mjs'
import { clipped, closesNote, copies, opens, picks, received, SHOW, shows } from './common.mjs'

const on = (name, role) => ({ name, place: 'Received', ...(role && { role }) })
const FIRST = 'Where should files go from now on?'
const TOGETHER_ALREADY = 'That’s a lot at once, so they’re in one folder.'

/** All of these are in `dir`, as they were sent, and the screen says so. `gone`: what isn't there any
    more. `copied`: Copy was pressed before, and this is what a paste has to find now */
async function areIn(t, paths, dir, { gone = [], copied }) {
  const said = await t.page.line('saved in')
  if (said?.path !== dir) throw new Error(`the screen says ${JSON.stringify(said)}, not ${dir}`)
  for (const p of paths) if (!same(p, join(dir, basename(p)))) throw new Error(`${basename(p)} isn’t the same in ${dir}`)
  for (const p of gone) if (existsSync(p)) throw new Error(`this is still there: ${p}`)
  return !t.clipboard || !copied || clipped(t, copied)
}
const isChosen = async (t, name) => (await t.page.has(on(name, 'radio')))?.on === true

/** The first delivery there ever was: it has to come before all others in the walk */
export async function firstDelivery(t) {
  const { page, check, studio, files, received: arrivals } = t
  const loose = 'Loose'
  const asks = () => page.says(FIRST)
  const file = files.file('first of all.txt', 700)
  const at = (dir) => join(dir, 'first of all.txt')
  const is = async (mode, dir) => {
    const me = await page.me()
    return me.receiveMode === mode && me.receiveDir === dir
  }

  const there = await check('The first delivery ever: Received asks where files go from now on; the way that’s set is chosen', async () => {
    await received(t, studio, file)
    if (!(await asks())) throw new Error('it doesn’t ask')
    if (!(await isChosen(t, loose))) throw new Error(`${loose} isn’t chosen`)
    await areIn(t, [file], arrivals, {})
  })
  if (there) {
    if (t.clipboard) await check('The first delivery: Copy, before it goes anywhere else', () => copies(t, on('Copy'), [at(arrivals)]))
    let before = arrivals
    for (const [name, mode, folder] of [
      ['Ithmo folder', 'app_folder', /^Ithmo$/],
      ['New folder each time', 'numbered', new RegExp(`^Ithmo \\d{3} – from ${studio.name}$`)],
      [loose, 'loose', null],
    ])
      await check(`The first delivery: “${folder ? name : 'loose, like a download'}”: it goes along at once, and so will what follows`, async () => {
        let dir
        await page.press(on(name, 'radio'), 'the file is there at once, nowhere else, and so is what was copied; the next ones go there, too', async () => {
          if (!(await isChosen(t, name))) return false
          dir = (await t.transfer(studio)).result.savedTo
          if (folder ? !folder.test(basename(dir)) || join(arrivals, basename(dir)) !== dir : dir !== arrivals) throw new Error(`it’s in ${dir}`)
          // (a folder that was made for it goes once it’s empty)
          await areIn(t, [file], dir, { gone: [at(before), ...(before === arrivals ? [] : [before])], copied: [at(dir)] })
          const next = mode === 'app_folder' ? dir : arrivals
          const said = await page.line('Files go to')
          if (said?.path !== next || /\.txt/.test(said.says)) throw new Error(`the bar says ${JSON.stringify(said)}, not ${next}`)
          return is(mode, next)
        })
        before = dir
        if (mode === 'numbered') await shows(t, on(SHOW), at(dir))
      })
    // Mission 12 §16: a folder of one's own. The system's dialog opens, and closed again it changes nothing. What it
    // would hand back is given to the core here: nothing can choose a folder in it from outside
    await check('The first delivery: a folder of one’s own: closing the dialog changes nothing; one that’s picked takes it along, and the bar names it', async () => {
      const id = (await t.transfer(studio)).id
      await picks(t, on('Change…'), true)
      if (!(await is('loose', arrivals)) || !same(file, at(arrivals))) throw new Error('it changed something')
      const own = join(t.root, 'Desktop', 'From the other one')
      mkdirSync(own, { recursive: true })
      for (const [dir, gone] of [[own, arrivals], [arrivals, own]]) {
        await page.invoke('portal_receive_into', { dir, transferId: id })
        await until('it’s there, and everything says so', async () => (await is('loose', dir)) && (await page.line('Files go to'))?.path === dir && areIn(t, [file], dir, { gone: [at(gone)] }).catch(() => false), 15_000)
      }
      const nowhere = join(t.root, 'not there', 'Backups')
      const said = await page.invoke('portal_receive_into', { dir: nowhere, transferId: id }).then(() => null, String)
      if (!said?.includes('“Backups” isn’t there any more.') || !(await is('loose', arrivals))) throw new Error(`a folder that isn’t there: ${said}`)
    })
    await check('The first delivery: it’s answered, and the next one doesn’t ask', async () => {
      await page.press(on('Done'), 'back to the Send screen', () => page.on(`Send to ${studio.name}`))
      await received(t, studio, files.file('second of all.txt'))
      if (await asks()) throw new Error('it asks again')
    })
  }
  await t.home()

  // (as Help → Show tips again does it: help.mjs presses that)
  const askAgain = () => page.invoke('portal_save_settings', { patch: { placeAsked: false } })
  await check('Asked, and left with Done: that’s an answer, too. In a low window the name opens the file', async () => {
    await askAgain()
    const third = files.file('third of all.txt')
    await received(t, studio, third)
    await until('it asks', asks)
    await t.low(async () => {
      await until('there’s no room for its picture', async () => !(await page.has({ name: /^Open /, place: 'Received, the picture' })))
      await opens(t, on('Open third of all.txt'), join(arrivals, 'third of all.txt'))
    })
    await page.press(on('Done'), 'back to the Send screen', () => page.on(`Send to ${studio.name}`))
    await received(t, studio, files.file('fourth of all.txt'))
    if (await asks()) throw new Error('it asks again')
    if (!(await is('loose', arrivals))) throw new Error('Done changed the setting')
  })
  await t.home()
  // Mission 12 §8: one is picked, and then the next key is Show in Finder: the choice counts all the same
  for (const [name, mode, folder] of [
    ['Ithmo folder', 'app_folder', /^Ithmo$/],
    ['New folder each time', 'numbered', new RegExp(`^Ithmo \\d{3} – from ${studio.name}$`)],
    ['Loose', 'loose', null],
  ])
    await check(`Asked: “${name}”, and then ${SHOW}: the next delivery goes there, too`, async () => {
      // (the way back to Loose begins with another one)
      if (mode === 'loose') await page.invoke('portal_save_settings', { patch: { receiveMode: 'numbered' } })
      await askAgain()
      const [one, next] = [files.file(`picked and shown, ${mode}.txt`), files.file(`the one after it, ${mode}.txt`)]
      await received(t, studio, one)
      await until('it asks', asks)
      const there = (dir) => (folder ? folder.test(basename(dir)) && dirname(dir) === arrivals : dir === arrivals)
      await page.press(on(name, 'radio'), 'it’s there', async () => (await isChosen(t, name)) && there((await t.transfer(studio)).result.savedTo))
      await shows(t, on(SHOW), join((await t.transfer(studio)).result.savedTo, basename(one)))
      const { savedTo } = await received(t, studio, next)
      if (!there(savedTo) || !same(next, join(savedTo, basename(next)))) throw new Error(`the next one went to ${savedTo}`)
      if ((await page.me()).receiveMode !== mode || (await asks())) throw new Error('the choice was lost, or it asks again')
      await t.system.closeFolders?.()
    })
  await page.invoke('portal_save_settings', { patch: { receiveMode: 'loose', receiveDir: arrivals } })
  await t.home()
  await check('Asked, and chosen in Settings meanwhile: Received doesn’t ask any more', async () => {
    await askAgain()
    const fifth = files.file('fifth of all.txt')
    await received(t, studio, fifth)
    await until('it asks', asks)
    await t.settings('Received files')
    await page.press({ name: 'New folder each time', role: 'radio', place: 'Settings, Received files' }, 'the next ones go into a new folder each', () => is('numbered', arrivals))
    await page.press({ name: 'Done', place: 'Settings' }, 'the delivery is on screen again, where it was, and nothing is asked', async () => (await page.on('Received')) && !(await asks()) && same(fifth, join(arrivals, 'fifth of all.txt')))
  })
  await page.invoke('portal_save_settings', { patch: { receiveMode: 'loose', receiveDir: arrivals } })
  await t.home()
}

/** More than fifty things at once: in one folder by themselves, and Received has the way back (Mission 12 §15) */
export async function many(t) {
  const { page, check, studio, files, received: arrivals } = t
  const paths = [...Array(52).keys()].map((i) => files.file(`slide ${String(i + 1).padStart(2, '0')}.txt`, 900 + i))
  paths.push(files.folder('Originals', { 'a.txt': 400, 'more/b.txt': 40 }))
  const loose = paths.map((p) => join(arrivals, basename(p)))
  const [LOOSE, TOGETHER] = ['Leave them loose', 'Keep them together']
  const always = on('Do this whenever more than 50 arrive', 'checkbox')
  const setting = async () => (await page.me()).many
  let folder

  const goes = {
    [TOGETHER]: ['they’re all in one folder at once, and none is left outside; what was copied is that folder', () => ({ dir: folder, gone: loose, copied: [folder] })],
    [LOOSE]: ['they’re all loose, and the folder is gone; what was copied follows', () => ({ dir: arrivals, gone: [folder], copied: loose })],
  }
  const choose = (name) =>
    page.press(on(name, 'radio'), goes[name][0], async () => {
      const { dir, ...more } = goes[name][1]()
      return (await isChosen(t, name)) && areIn(t, paths, dir, more)
    }, { ms: 20_000 })

  const there = await check('More than fifty at once: they’re in one folder, and Received says so and has the way back', async () => {
    await received(t, studio, ...paths)
    if (!(await page.says(TOGETHER_ALREADY)) || (await page.says(FIRST))) throw new Error('it doesn’t say so, or it asks something else')
    if (!(await isChosen(t, TOGETHER))) throw new Error('they aren’t together, by what’s chosen')
    folder = join(arrivals, (await t.transfer(studio)).putAway.folder)
    if (!new RegExp(`^From ${studio.name}, \\d{1,2} [A-Z][a-z]{2}$`).test(basename(folder))) throw new Error(`the folder is called ${basename(folder)}`)
    await areIn(t, paths, folder, { gone: loose })
    if (await page.has(always)) throw new Error('“Do this whenever…” is there while they’re where Settings puts them')
  })
  if (there) {
    if (t.clipboard) await check('More than fifty at once: Copy copies their folder', () => copies(t, on('Copy'), [folder]))
    await check(`More than fifty at once: ${SHOW} shows their folder; loose; and once more there and back`, async () => {
      await shows(t, on(SHOW), folder)
      for (const name of [LOOSE, TOGETHER, LOOSE, TOGETHER]) await choose(name)
    })
    await check('More than fifty at once: “Do this whenever…” is what’s chosen, now or later, until it’s taken off', async () => {
      await choose(LOOSE)
      const ticked = async (is) => (await page.find(always)).on === is
      if ((await setting()) !== 'folder') throw new Error('it’s remembered without being asked')
      await page.press(always, 'the next ones stay loose', async () => (await setting()) === 'loose' && ticked(true))
      await choose(TOGETHER)
      await until('the tick means this one now', async () => (await setting()) === 'folder' && ticked(true))
      await page.press(always, 'it’s the other one again', async () => (await setting()) === 'loose' && ticked(false))
      await page.press(always, 'the next ones go into one folder', async () => (await setting()) === 'folder' && ticked(true))
    })
    await t.home()
    await check('More than fifty at once, once more: a folder of their own, beside the one that has the name', async () => {
      await received(t, studio, ...paths)
      await areIn(t, paths, `${folder} (2)`, { gone: loose })
      if (!paths.every((p) => same(p, join(folder, basename(p))))) throw new Error('the ones from before aren’t as they were')
    })
  }
  await page.invoke('portal_save_settings', { patch: { many: 'folder' } })
  await t.home()
  await check('More than fifty at once: one was worked on meanwhile and one is gone: only the others go along, and it says so', async () => {
    await received(t, studio, ...paths)
    const theirs = `${folder} (3)`
    const [mine, away] = [paths[2], paths[3]].map((p) => join(theirs, basename(p)))
    appendFileSync(mine, 'and what I think of it')
    const now = readFileSync(mine)
    unlinkSync(away)
    const rest = paths.filter((_, i) => i !== 2 && i !== 3)
    await page.press(on(LOOSE, 'radio'), 'the others are loose; it says what stayed and what wasn’t there', async () => {
      await areIn(t, rest, arrivals, { gone: rest.map((p) => join(theirs, basename(p))) })
      if (existsSync(loose[2]) || !readFileSync(mine).equals(now)) throw new Error('what was worked on isn’t where it was, as it was')
      return page.says(`1 item stayed in ${basename(theirs)}. 1 item wasn’t there any more.`)
    }, { ms: 20_000 })
    if (t.clipboard) {
      await copies(t, on('Copy'), loose.flatMap((p, i) => (i === 3 ? [] : [i === 2 ? mine : p])))
      await until('it says that one couldn’t be copied', () => page.says(`1 of them isn’t in ${basename(theirs)} any more, so it wasn’t copied.`))
    }
  })
  await t.home()
  // (he pressed it eight times and nothing happened: all of them had been moved by hand)
  await check('More than fifty at once: all of them were moved by hand: it says so once, and there’s nothing left to choose', async () => {
    await received(t, studio, ...[...Array(51).keys()].map((i) => files.file(`page of notes ${String(i + 1).padStart(2, '0')}.txt`, 300 + i)))
    const { savedTo } = (await t.transfer(studio)).result
    renameSync(savedTo, join(t.root, 'moved by hand'))
    await page.press(on(LOOSE, 'radio'), 'it says that they aren’t there any more, and the pictures go', async () =>
      (await page.says(`They aren’t in ${basename(savedTo)} any more. They may have been moved or deleted.`)) && !(await page.has(on(LOOSE, 'radio'))) && !(await page.has(on(TOGETHER, 'radio'))))
  })
  await t.home()
  await t.home()
  // Mission 12 §5: a new computer's first delivery can have so many
  await check('More than fifty at once, and asked where files go: one line says that they’re in one folder and has the way back; it answers nothing', async () => {
    await page.invoke('portal_save_settings', { patch: { placeAsked: false } })
    const first = [...Array(51).keys()].map((i) => files.file(`first slide ${String(i + 1).padStart(2, '0')}.txt`, 700 + i))
    const side = first.map((p) => join(arrivals, basename(p)))
    const { savedTo: own } = await received(t, studio, ...first)
    await until('it asks', () => page.says(FIRST))
    if (dirname(own) !== arrivals || !basename(own).startsWith(`From ${studio.name}, `)) throw new Error(`they’re in ${own}`)
    await areIn(t, first, own, { gone: side })
    await page.press(on(LOOSE, 'button'), 'they’re all loose, and it still asks', async () => (await areIn(t, first, arrivals, { gone: [own] })) && page.says(FIRST), { ms: 20_000 })
    await page.press(on(TOGETHER, 'button'), 'they’re in one folder again', async () => {
      const { savedTo } = (await t.transfer(studio)).result
      return savedTo !== arrivals && areIn(t, first, savedTo, { gone: side })
    }, { ms: 20_000 })
    // The picture that's ticked already: that's the answer for what follows, and these stay where they are
    const { result: { savedTo: kept }, putAway } = await t.transfer(studio)
    if (!(await isChosen(t, 'Loose')) || putAway.answered) throw new Error('it’s answered already, or another one is chosen')
    await page.press(on('Loose', 'radio'), 'it’s answered, and nothing moves', async () => {
      const { putAway: now } = await t.transfer(studio)
      return now.answered && !now.moving
    })
    if ((await t.transfer(studio)).result.savedTo !== kept) throw new Error('the picture has moved them out of their folder')
    await areIn(t, first, kept, { gone: side })
    await page.press(on('Done'), 'back to the Send screen', () => page.on(`Send to ${studio.name}`))
  })
}

/** Names that are taken there, and what isn't there any more when it's opened or copied */
export async function takenAndGone(t) {
  const { page, check, studio, files, received: arrivals } = t
  const where = basename(arrivals)
  const numbered = (name) => join(arrivals, name.replace('.txt', ' (2).txt'))
  /** The same names twice, with something else in them the second time */
  const twice = async (...names) => {
    const send = () => received(t, studio, ...names.map((name) => files.file(name, 500)))
    await send()
    const before = names.map((name) => holds(join(arrivals, name)))
    await t.home()
    await send()
    for (const [i, name] of names.entries()) {
      if (holds(join(arrivals, name)) !== before[i]) throw new Error(`the first ${name} isn’t as it was`)
      if (!same(join(files.root, name), numbered(name))) throw new Error(`the second ${name} isn’t in ${numbered(name)}`)
    }
  }
  await check('A name that’s taken there: it’s saved under another one, and Received says so', async () => {
    await twice('agenda.txt')
    if (!(await page.says('Saved as “agenda (2).txt”: there was already one with that name.'))) throw new Error('it doesn’t say so')
  })
  await t.home()
  await check('Three names that are taken there: which ones stands in a card; Done and Esc close it', async () => {
    const names = ['minutes', 'notes', 'people']
    await twice(...names.map((name) => `${name}.txt`))
    if (!(await page.says('3 names were taken'))) throw new Error('it doesn’t say so')
    const card = '“3 names were taken”'
    const open = () => page.press(on('Show the names that were taken'), 'a card says which, and what they’re saved as', async () => {
      const text = await page.text()
      return (await page.has({ name: 'Done', place: card })) && names.every((name) => text.includes(`saved as “${name} (2).txt”`))
    })
    const closed = async () => !(await page.has({ name: 'Done', place: card })) && page.on('Received')
    await open()
    await page.press({ name: 'Done', place: card }, 'the card goes', closed)
    await open()
    await page.key('Escape')
    await until('Esc closes only the card', closed)
  })
  await t.home()

  await check('It isn’t there any more when it’s opened, or copied: it says so', async () => {
    await received(t, studio, files.file('here and gone.txt'))
    renameSync(join(arrivals, 'here and gone.txt'), join(t.root, 'put elsewhere.txt'))
    const words = `It isn’t in ${where} any more. It may have been moved or deleted.`
    const not = 'That file didn’t open'
    await page.press({ name: 'Open here and gone.txt', place: 'Received, the picture' }, 'it isn’t there any more, and a note says so', () => page.notes(not, words))
    if (!t.system.folders) await closesNote(t)
    else {
      await page.press({ name: 'Open the folder', place: `Note “${not}”` }, 'the file manager shows the folder where it was', async () => (await t.system.folders()).some((f) => basename(f.path) === where), { ms: 20_000 })
      await t.system.closeFolders()
    }
    await page.press(on('Copy'), 'it isn’t there any more, and under its name it says so', async () => (await page.line(words))?.says === words)
  })
  await t.home()
  await check('One of two isn’t there any more: Copy takes the other, and says so; none of them: it says that', async () => {
    const paths = ['still here.txt', 'not here.txt'].map((name) => files.file(name))
    await received(t, studio, ...paths)
    const [here, gone] = paths.map((p) => join(arrivals, basename(p)))
    renameSync(gone, join(t.root, 'put elsewhere, too.txt'))
    if (t.clipboard) {
      await copies(t, on('Copy'), [here])
      await until('it says so', () => page.line(`1 of them isn’t in ${where} any more, so it wasn’t copied.`))
    }
    renameSync(here, join(t.root, 'put elsewhere at last.txt'))
    await page.press(on('Copy'), 'it isn’t there any more, and under its name it says so', () => page.line(`They aren’t in ${where} any more. They may have been moved or deleted.`))
  })
  await t.home()
}
