/* What several parts of the walk do: put files on the send list and send them, see where they
   arrived, and press the keys that open something of the system's. */
import { existsSync, readdirSync } from 'node:fs'
import { basename, dirname, join } from 'node:path'
import { win } from '../lib/app.mjs'
import { same } from '../lib/files.mjs'
import { sleep, until } from '../lib/wait.mjs'

export const MB = 1_000_000
/** (Linux wears the Mac's clothes: nobody's Ithmo runs there) */
export const SHOW = win ? 'Show in File Explorer' : 'Show in Finder'
/** Slow enough to press a few keys while it moves */
export const SLOW = 3 * MB

/** The files are on the send list, handed over as "Send with Ithmo" does */
export async function list(t, ...paths) {
  await t.handOver(...paths)
  await until(`${paths.length} on the send list, counted`, async () => (await t.page.on(paths.length === 1 ? '1 item' : `${paths.length} items`)) && !(await t.page.says('Counting')), 15_000)
}

/** On the send list, then sent with the big key: the other computer is asked */
export async function offer(t, who, ...paths) {
  await list(t, ...paths)
  who.now()
  let there
  await t.page.press({ name: `Send to ${who.name}` }, 'the other computer is asked', async () => {
    there ??= await who.event('transfer', (x) => x.direction === 'in' && x.phase === 'offered', 5000)
    return t.page.on(`Waiting for ${who.name} to accept`)
  })
  return there
}

/** It's under way: at the pace the line allows */
export async function moving(t, who, ...paths) {
  const { id } = await offer(t, who, ...paths)
  who.line.rate = SLOW
  await who.order('accept')
  await until('it’s on its way', async () => (await t.page.on(`Sending to ${who.name}`)) && (await t.transfer(who)).bytes > 0, 15_000)
  return id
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

/** What came before it was stopped is gone */
export const nothingLeft = (folder) => {
  const parts = join(folder, '.ithmo-incoming')
  if (existsSync(parts) && readdirSync(parts).length) throw new Error(`parts of it are still in ${parts}`)
  return true
}

/** The other computer sends these; the window shows its question */
export async function incoming(t, who, ...paths) {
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

/** Windows: the first folder that a program has File Explorer show can come without the selection
    it asked for (system.mjs asks for one, too, without Ithmo). So the first one is only looked at,
    and told in the report; from the second on the file has to be selected. */
let first = win

/** Show in File Explorer / Finder: the system was told the right path, and has it selected */
export async function shows(t, want, path) {
  const { page, system } = t
  const told = async () => {
    const asked = await page.asked('plugin:opener|reveal_item_in_dir')
    const paths = asked.flatMap((a) => a.paths ?? [a.path])
    if (paths.length !== 1 || paths[0] !== path) throw new Error(`the system was told to show ${JSON.stringify(paths)}, not ${path}`)
    return true
  }
  if (first) {
    first = false
    await page.press(want, 'the file manager opens the folder it’s in', async () => (await told()) && (await system.folders()).some((f) => f.path === dirname(path)), { ms: 20_000 })
    await sleep(3000)
    t.checks.note(`the first time Ithmo has File Explorer show a file, ${(await system.selected()).includes(path) ? 'it’s selected' : 'its folder opens and nothing is selected'}`)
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

/** Add files, Add folder, Change…: the system's own dialog opens. (Nothing is chosen in it: the
    walk's files come by "Send with Ithmo".) */
export async function picks(t, want, folders) {
  const { page, system } = t
  if (!system.picker) return
  await page.press(
    want,
    `the system’s dialog for choosing ${folders ? 'a folder' : 'files'} opens`,
    async () => {
      const [asked] = await page.asked('plugin:dialog|open')
      if (!asked) throw new Error('nobody asked the system for it')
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
