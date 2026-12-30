/* What several parts of the walk do: put files on the send list and send them, see where they
   arrived and that nothing is kept of what was cancelled, and press the keys that open something
   of the system's. */
import { execFileSync } from 'node:child_process'
import { chmodSync } from 'node:fs'
import { userInfo } from 'node:os'
import { basename, dirname, join } from 'node:path'
import { win } from '../lib/app.mjs'
import { same, whatsNew } from '../lib/files.mjs'
import { sleep, until } from '../lib/wait.mjs'

export const MB = 1_000_000
/** (Linux wears the Mac's clothes: nobody's Ithmo runs there) */
export const SHOW = win ? 'Show in File Explorer' : 'Show in Finder'
/** Slow enough to press a few keys while it moves */
export const SLOW = 3 * MB

/** What the send list's screen is called with so many on it: once somebody can take them, a large window says
    that they're ready (`wideTitle` in readyLogic.ts), and the walk fills a Mac's small screen for some checks (`roomy`) */
export const listOf = (n) => (n === 1 ? /^(1 item|Ready to send)$/ : new RegExp(`^${n} items( ready to send)?$`))

/** The files are on the send list, handed over as "Send with Ithmo" does */
export async function list(t, ...paths) {
  await t.handOver(...paths)
  await until(`${paths.length} on the send list, counted`, async () => (await t.page.on(listOf(paths.length))) && !(await t.page.says('Counting')), 15_000)
}

/** Cancelled means that nothing is kept (§3.8). This looks before files go anywhere; what comes back
    is asked once they were cancelled, by whomever and whenever: there's nothing new in the folder
    they were going to, nothing hidden, no empty folder, and they're in nobody's History. */
export async function nothingKept(t, who) {
  const folders = [who.receive, t.received]
  const since = folders.map(whatsNew)
  const listed = async () => `${(await t.page.snap()).historyCount} here, ${(await who.status()).historyCount} there`
  const before = await listed()
  return async () => {
    const left = since.flatMap((news, i) => news().map((name) => join(folders[i], name)))
    if (left.length) throw new Error(`this is left of it: ${left.join(', ')}`)
    const now = await listed()
    if (now !== before) throw new Error(`it’s in History: ${before} before, ${now} now`)
    return true
  }
}

/** The line under "Sending to …" once nobody there has answered for a second */
export const waits = (t, who) => t.page.says(`Waiting for ${who.name} to accept`)

/** On the send list, then sent with the big key: the other computer is asked. The screen it's on
    from now on is the same one until it ends. (Without paths: what's on the list already) */
export async function offer(t, who, ...paths) {
  if (paths.length) await list(t, ...paths)
  who.nothingKept = await nothingKept(t, who)
  who.now()
  let there
  await t.page.press({ name: `Send to ${who.name}` }, 'the other computer is asked', async () => {
    there ??= await who.event('transfer', (x) => x.direction === 'in' && x.phase === 'offered', 5000)
    return (await t.page.on(`Sending to ${who.name}`)) && waits(t, who)
  })
  return there
}

/** It's under way: at the pace the line allows */
export async function moving(t, who, ...paths) {
  const { id } = await offer(t, who, ...paths)
  who.line.rate = SLOW
  await who.order('accept')
  await until('it’s on its way', async () => (await t.page.on(`Sending to ${who.name}`)) && (await t.transfer(who)).bytes > 0 && !(await waits(t, who)), 15_000)
  return id
}

/** To a computer that takes files by itself: nobody is asked, and it's under way at once */
export async function goes(t, who, ...paths) {
  await list(t, ...paths)
  who.nothingKept = await nothingKept(t, who)
  who.line.rate = SLOW
  who.now()
  await t.page.press({ name: `Send to ${who.name}` }, 'it goes there, and nobody has to answer', async () => (await t.page.on(`Sending to ${who.name}`)) && (await t.transfer(who)).bytes > 0, { ms: 15_000 })
  return (await t.transfer(who)).id
}

/** Cancel asks first. `out`: it goes there; else it comes from there */
export async function cancels(t, who, place, out = true) {
  const question = out ? `Stop sending? Nothing is kept on ${who.name}.` : `Stop receiving? What arrived is removed; it stays on ${who.name}.`
  await t.page.press({ name: 'Cancel', place }, 'it asks first', () => t.page.says(question))
}

/** Cancel, and Stop */
export async function stops(t, who, place, out = true) {
  await cancels(t, who, place, out)
  let told
  await t.page.press({ name: out ? 'Stop sending' : 'Stop receiving', place }, 'it’s cancelled here and there, and nothing of it is kept', async () => {
    told ??= await who.event('transfer', (x) => x.phase === 'cancelled', 5000)
    return (await t.page.on('Cancelled')) && who.nothingKept()
  }, { ms: 15_000 })
}

/** Ithmo may not open this file, until the answer is called; it's still there, with its size and date */
export function forbidden(path) {
  const rights = (...how) => execFileSync('icacls', [path, ...how], { stdio: 'ignore' })
  if (win) rights('/deny', `${userInfo().username}:(RD)`)
  else chmodSync(path, 0o000)
  return () => (win ? rights('/remove:d', userInfo().username) : chmodSync(path, 0o644))
}

/** Everything arrived there, whole */
export async function arrived(who, id, paths, ms = 60_000) {
  const { result } = await who.event('transfer', (x) => x.id === id && x.phase === 'done', ms)
  for (const path of paths) if (!same(path, join(result.savedTo, basename(path)))) throw new Error(`${basename(path)} isn’t the same there (${result.savedTo})`)
  return result
}

/** A folder with two files that only the disk tells apart: an é in one piece, and an e with its
    accent behind it. Where they arrive that's the same name, so one is called something else. (A
    Mac's disk takes them for the same, too, so there this can't come up between two folders of
    one computer.) */
export const twins = ({ files }) => files.folder('Twins', { 'caf\u00e9.txt': 100, 'cafe\u0301.txt': 200 })
export const CHANGED = /saved as “caf\u00e9 \(2\)\.txt”: another item in this transfer had the same name/

/** Something went wrong, and a note says so (§7.2). Its key does the same once more: `cmd` is asked
    again, and as nothing has changed, the note comes again. Then its × */
export async function triesAgain(t, title, cmd) {
  const { page } = t
  const place = `Note “${title}”`
  await page.press({ name: 'Try again', place }, 'it’s tried once more, and the note says that it didn’t work', async () => (await page.asked(cmd)).length === 1 && page.notes(title))
  await closesNote(t)
}
export const closesNote = (t) => t.page.press({ name: 'Dismiss', place: 'Note' }, 'the note goes', async () => !(await t.page.note()))

/** × on what was added to a send, or on one of them: the first press only makes it red, the second takes it off
    (Mission 12 §17). `then`: what's so after that */
export async function takesOff(t, place, what, then) {
  const { page } = t
  const [key, again] = [{ name: `Remove ${what}`, place }, { name: `Remove ${what}: press again`, place }]
  const before = JSON.stringify((await page.snap()).transfers.map((x) => x.added?.things?.length ?? 0))
  await page.press(key, 'it turns into a red Remove, and nothing is taken off yet', async () => !!(await page.has(again)))
  await sleep(500) // (a double click counts once)
  if (JSON.stringify((await page.snap()).transfers.map((x) => x.added?.things?.length ?? 0)) !== before) throw new Error('one press took it off')
  await page.press(again, 'it’s off, and the send goes on', then)
}

/** What was left out, or called something else, stands in a card of its own */
export async function names(t, place, name, card, words) {
  const done = { name: 'Done', place: card }
  await t.page.press({ name, place }, 'a card says which, and why', async () => (await t.page.has(done)) && t.page.says(words))
  await t.page.press(done, 'the card goes', async () => !(await t.page.has(done)) && t.page.on(place))
}

/** The other computer sends these; the window shows its question */
export async function incoming(t, who, ...paths) {
  who.nothingKept = await nothingKept(t, who)
  await who.send(...paths)
  await until('it asks whether to take them', () => t.page.on(new RegExp(`^${who.name} wants to send you `)), 15_000)
}

/** The same, answered with Accept: it's under way, at the pace the line allows */
export async function coming(t, who, ...paths) {
  await t.home()
  who.line.rate = SLOW
  await incoming(t, who, ...paths)
  await t.page.press({ name: 'Accept' }, 'they start to arrive', async () => (await t.page.on(`Receiving from ${who.name}`)) && (await t.transfer(who)).bytes > 0, { ms: 15_000 })
}

/** The same, answered with Accept, and all there */
export async function received(t, who, ...paths) {
  await incoming(t, who, ...paths)
  await t.page.press({ name: 'Accept' }, 'they arrive', () => t.page.on('Received'), { ms: 60_000 })
  return (await t.transfer(who)).result
}

/** Windows: the first time File Explorer shows a folder, it can leave out the selection it was asked
    for (it does so without Ithmo, too: system.mjs asks it about a folder of its own). So a folder's
    first time is only looked at, and told in the report; from its second on the file has to be
    selected. */
export const shown = new Set()

/** Show in File Explorer / Finder: the system was told the right path, and has it selected */
export async function shows(t, want, path) {
  const { page, system } = t
  const told = async () => {
    const asked = await page.asked('plugin:opener|reveal_item_in_dir')
    const paths = asked.flatMap((a) => a.paths ?? [a.path])
    if (paths.length !== 1 || paths[0] !== path) throw new Error(`the system was told to show ${JSON.stringify(paths)}, not ${path}`)
    return true
  }
  if (win && !shown.has(dirname(path))) {
    shown.add(dirname(path))
    await page.press(want, 'the file manager opens the folder it’s in', async () => (await told()) && (await system.folders()).some((f) => f.path === dirname(path)), { ms: 20_000 })
    await sleep(3000)
    t.checks.note(`the first time Ithmo has File Explorer show ${basename(dirname(path))}, ${(await system.selected()).includes(path) ? 'the file is selected' : 'the folder opens and nothing is selected'}`)
    await system.closeFolders()
    await until('the folder is closed', async () => !(await system.folders()).length)
  }
  await page.press(
    want,
    'the file manager opens, with exactly this selected',
    async () => {
      await told()
      if (!system.selected) return true
      const chosen = await system.selected()
      if (!chosen.includes(path)) throw new Error(`${system.name} has selected ${JSON.stringify(chosen)}`)
      return true
    },
    { ms: 20_000 },
  )
  if (system.closeFolders) await system.closeFolders()
}

/** Are exactly these on the system's clipboard, by where they are? */
export async function clipped(t, paths) {
  const { files } = await t.system.clipboard()
  if (JSON.stringify([...files].sort()) !== JSON.stringify([...paths].sort())) throw new Error(`the clipboard holds ${files.length}: ${JSON.stringify(files).slice(0, 400)}`)
  return true
}
/** Copy: what's on the system's clipboard then are these files, where they were saved */
export const copies = (t, want, paths) => t.page.press(want, 'the clipboard holds these files, where they were saved', () => clipped(t, paths))

/** What stands on Received is opened, by its picture or by its name. The first time the program for
    such files has to start; after that it's there already, and that it's this file is what counts. */
let started = false
export async function opens(t, want, path) {
  const { page, system } = t
  const programs = async () => (system.picker ? (await system.ask('programs')).names : [])
  const before = await programs()
  const starts = async () => started || !system.picker || (await programs()).some((p) => !before.includes(p))
  await page.press(
    want,
    'the program for such files opens, with this one',
    async () => {
      const asked = await page.asked('portal_open_file')
      if (asked.length !== 1 || asked[0].path !== path) throw new Error(`it opens ${JSON.stringify(asked)}`)
      return starts()
    },
    { ms: 20_000 },
  )
  started = true
}

/** Add files, Add folder, Change…: the system's own dialog opens. (Nothing is chosen in it: the
    walk's files come by "Send with Ithmo".) */
export async function picks(t, want, folders) {
  const { page, system } = t
  if (!system.picker) return
  await page.press(
    want,
    `the system’s dialog for choosing ${folders ? 'a folder' : 'files'} opens`,
    async () => {
      // (on Windows Ithmo has one of its own for files: it takes the folders that are marked, too)
      const own = win && !folders
      const [asked] = await page.asked(own ? 'portal_pick' : 'plugin:dialog|open')
      if (!asked) throw new Error('nobody asked the system for it')
      if (own) return system.picker()
      if (!!asked.options.directory !== folders) throw new Error(`asked for ${JSON.stringify(asked.options)}`)
      return system.picker()
    },
    { ms: 15_000 },
  )
  await system.closePicker()
  await until('the dialog is closed', async () => !(await system.picker()))
}

/** Sent and arrived, without a look at every step (that's in sending.mjs): the other computer
    takes everything by itself */
export async function quickly(t, who, ...paths) {
  const { page } = t
  await who.order('incoming always')
  try {
    await list(t, ...paths)
    who.now()
    await page.press({ name: `Send to ${who.name}` }, 'they go, and arrive', async () => who.event('transfer', (x) => x.direction === 'in' && x.phase === 'done', 20_000))
    await until('it says Sent', () => page.on('Sent'))
    await t.home()
  } finally {
    await who.order('incoming ask')
  }
}
