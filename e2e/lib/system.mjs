/* What only the system knows, asked from outside Ithmo: whether its window is really on screen,
   what's really on the clipboard, what File Explorer or Finder has selected.
   Linux (nobody's Ithmo runs there, it only drives the page): next to nothing. */
import { execFile, spawn } from 'node:child_process'
import { mkdtempSync, realpathSync, writeFileSync } from 'node:fs'
import { homedir, tmpdir } from 'node:os'
import { join } from 'node:path'
import { createInterface } from 'node:readline'
import { fileURLToPath } from 'node:url'
import { promisify } from 'node:util'
import { mac, win } from './app.mjs'
import { sleep, until } from './wait.mjs'

const run = promisify(execFile)
const beside = (file) => fileURLToPath(new URL(file, import.meta.url))
const MAIN = 'Ithmo'

async function windows() {
  const child = spawn('powershell.exe', ['-NoProfile', '-NonInteractive', '-ExecutionPolicy', 'Bypass', '-Sta', '-File', beside('windows.ps1')], {
    stdio: ['pipe', 'pipe', 'inherit'],
  })
  const answers = new Map()
  let ready = false
  let ended = null
  child.once('exit', (code) => (ended = `the helper for Windows ended (${code})`))
  createInterface({ input: child.stdout }).on('line', (line) => {
    const said = JSON.parse(line)
    if (said.ready) ready = true
    else answers.set(said.id, said)
  })
  await until('the helper for Windows is ready', () => ready, 60_000)
  let id = 0
  const ask = async (what, given = {}) => {
    const n = ++id
    child.stdin.write(`${JSON.stringify({ ...given, do: what, id: n })}\n`)
    const said = await until(`Windows says: ${what}`, () => {
      if (ended) throw new Error(ended)
      return answers.get(n)
    }, 30_000)
    answers.delete(n)
    if (said.failed) throw new Error(`Windows, asked for “${what}”: ${said.failed}`)
    return said
  }
  // (with this title and a size: there are helpers of the framework's, too. Ithmo's small window has
  // the same title as the big one, which is the one that's there first)
  const all = async () => (await ask('windows')).windows
  let main
  const named = async (title) => {
    const some = (await all()).filter((w) => w.Title === title && !w.Tool && w.W > 100)
    if (title !== MAIN) return some[0]
    main ??= some[0]?.Handle
    return some.find((w) => w.Handle === main)
  }
  const openFolder = async () => {
    if ((await ask('folders')).folders.length) return
    await ask('open folder', { path: homedir() })
    await until('a folder is open in File Explorer', async () => (await ask('folders')).folders.length, 30_000)
  }
  // The first folder that a program has File Explorer show can come without the selection it asked
  // for. How that is on this computer, without Ithmo: this helper asks twice (see `shows` in
  // walk/common.mjs). File Explorer is awake then, too
  const file = join(realpathSync.native(mkdtempSync(join(tmpdir(), 'ithmo-e2e-'))), 'wake up.txt')
  writeFileSync(file, '')
  for (const time of ['first', 'second']) {
    await ask('reveal', { path: file })
    await until('File Explorer is awake', async () => (await ask('folders')).folders.length, 30_000)
    await sleep(2000)
    const [{ selected }] = (await ask('folders')).folders
    console.log(`(this helper’s ${time} folder in File Explorer: ${selected.length ? 'the file is selected' : 'nothing is selected'})`)
    await ask('close folders')
    await until('the folder is closed', async () => !(await ask('folders')).folders.length)
  }
  return {
    name: 'File Explorer',
    ask,
    all,
    /** Ithmo was started anew: it has another window now */
    anew: () => (main = undefined),
    /** The window as a person sees it; null when there's none. `front`: it has the keyboard */
    async window(title = MAIN) {
      const w = await named(title)
      if (!w) return null
      return { handle: w.Handle, shown: w.Visible && !w.Cloaked && !w.Minimised, minimised: w.Minimised, large: w.Maximised, front: await this.focused?.(), onTaskbar: w.Visible && !w.Cloaked && !w.Owned, x: w.X, y: w.Y, w: w.W, h: w.H }
    },
    /** What the taskbar leaves of the screen. (The window reaches 8 pixels further on three sides than
        anybody sees: that's where it's taken hold of to change its size.) */
    room: () => ask('room'),
    unseen: 8,
    click: ({ x, y }) => ask('click', { x: Math.round(x), y: Math.round(y) }),
    /** Somebody works in another program now: its window is in front and has the keyboard */
    async elsewhere() {
      await openFolder()
      await sleep(500)
      await ask('work in folder')
    },
    /** Its lower edge is pushed up by this much */
    lower: async (px) => {
      const { Handle: handle, W: w, H: h } = await named(MAIN)
      await ask('size', { handle, w, h: h - px })
    },
    /** It's moved to there, and made as large as that */
    place: async (at) => ask('place', { ...at, handle: (await named(MAIN)).Handle }),
    /** "Automatically hide the taskbar", on or off */
    hides: (on) => ask('taskbar', { hides: on }),
    /** The upper edge of the taskbar at this moment */
    bar: async () => (await ask('taskbar')).top,
    /** Its key on the taskbar, when it's minimised */
    async restore(title = MAIN) {
      await ask('restore', { handle: (await named(title)).Handle })
    },
    /** The same key, really pressed: how a person gets at a window that lies behind others */
    async taskbar() {
      const { icons } = await ask('tray')
      const key = icons.find((i) => i.name.startsWith(MAIN) && /TaskList/i.test(i.class) && i.free)
      if (!key) throw new Error(`Ithmo has no key on the taskbar: ${icons.map((i) => `${i.name} (${i.class})`).join(', ')}`)
      await ask('click', { x: key.x, y: key.y })
      await until('the window is in front', async () => (await this.window()).front, 5000)
    },
    clipboard: () => ask('clipboard'),
    /** Somebody copies this: `{ text }`, `{ textOf: a file }` or `{ files }`; `private`: as a password manager does */
    copy: (what) => ask('copy', what),
    folders: async () => (await ask('folders')).folders,
    selected: async () => (await ask('folders')).folders.flatMap((f) => f.selected),
    closeFolders: () => ask('close folders'),
    /** A file picker of the system's that's open (its title), and closing it */
    picker: async () => (await all()).find((w) => w.Class === '#32770' && w.Visible)?.Title ?? null,
    async closePicker() {
      for (const w of (await all()).filter((d) => d.Class === '#32770' && d.Visible)) await ask('close', { handle: w.Handle })
    },
    /** Ithmo's icon beside the clock: a click on it, or a line of its menu (or one in a line's own
        menu). What comes back: the lines of each menu that opened */
    async tray(...path) {
      const click = async () => {
        const icon = await until('Ithmo’s icon is beside the clock', async () => {
          const { icons } = await ask('tray')
          // (its key on the taskbar has its name, too)
          const it = icons.find((i) => i.name.startsWith(MAIN) && !/TaskList/i.test(i.class) && i.free)
          if (it) return it
          // (in the drawer behind the arrow)
          const drawer = icons.find((i) => /hidden icons/i.test(i.name) && i.free)
          if (drawer) await ask('click', { x: drawer.x, y: drawer.y })
          await sleep(1000)
          throw new Error(`these are there: ${icons.map((i) => `${i.name} (${i.class})`).join(', ')}`)
        }, 10_000)
        await ask('click', { x: icon.x, y: icon.y, right: path.length > 0 })
      }
      await click()
      // (the drawer closes by itself, now and then just as the mouse gets there)
      for (let i = 0; path.length && i < 2; i++) {
        if (await until('its menu opens', async () => (await ask('menu')).items.some((line) => line.name === path[0]), 2500).catch(() => false)) break
        await ask('keys', { codes: [0x1b] })
        await click()
      }
      const levels = []
      for (const line of path) {
        const at = await until(`“${line}” is in the menu`, async () => {
          const { items, menus } = await ask('menu')
          const it = items.find((i) => i.name === line)
          if (!it) throw new Error(`these are: ${items.map((i) => i.name).join(', ')} (${menus} menus are open)`)
          // (without the greyed ones and what's between them; those of the menu before are there, too)
          levels.push(items.filter((i) => i.name && i.on && !levels.flat().includes(i.name)).map((i) => i.name))
          return it
        }, 5000)
        await ask('click', { x: at.x, y: at.y })
      }
      return levels
    },
    /** Windows shuts down, as far as Ithmo can tell. How long Ithmo held it up, in milliseconds */
    endsSession: async () => (await ask('end session')).took,
    /** Ithmo's shortcut for Send clipboard, Ctrl+Alt+Shift+C, pressed while another program is in front */
    shortcut: () => ask('keys', { codes: [0x11, 0x12, 0x10, 0x43] }),
    /** (of the whole screen, or of a piece of it) */
    picture: (file, piece) => ask('picture', { file, ...piece }),
    close: () => child.kill(),
  }
}

async function macos(first) {
  let pid = first
  const ask = async (what, given = {}) => {
    const { stdout } = await run('osascript', ['-l', 'JavaScript', beside('macos.jxa.js'), JSON.stringify({ pid, ...given, do: what })], { timeout: 30_000 })
    return JSON.parse(stdout)
  }
  // (the small window that asks has the big one's title; it's 440 wide, always)
  const named = async (title) => {
    const { windows: all } = await ask('windows')
    const w = all.find((x) => x.title === title && (title !== MAIN || x.w !== 440))
    return w
  }
  // (macOS takes an ä apart, into an a and its dots, wherever it hands a path on. It's the same file)
  const real = (paths) => paths.map((p) => {
    try {
      return realpathSync(p).normalize()
    } catch {
      return p.normalize()
    }
  })
  return {
    name: 'Finder',
    ask,
    anew: (now) => (pid = now),
    all: async () => (await ask('windows')).windows,
    /** (a window that's hidden isn't in the list at all) */
    async window(title = MAIN) {
      const w = await named(title)
      if (!w) return { shown: false, minimised: false, large: false, front: false }
      return { shown: !w.minimised, minimised: w.minimised === true, large: w.full === true, front: await this.focused?.(), x: w.x, y: w.y, w: w.w, h: w.h }
    },
    room: () => ask('room'),
    unseen: 0,
    click: (at) => ask('click', at),
    async elsewhere() {
      await run('open', [homedir()])
      await until('a folder is open in Finder', async () => (await ask('folders')).folders.length, 15_000)
      await ask('work in finder')
    },
    lower: async (px) => {
      const { w, h } = await named(MAIN)
      await ask('size', { title: MAIN, w, h: h - px })
    },
    place: (at) => ask('place', { title: MAIN, ...at }),
    /** "Automatically hide and show the Dock", on or off (the Dock starts anew with it) */
    async hides(on) {
      await run('defaults', ['write', 'com.apple.dock', 'autohide', '-bool', String(on)])
      await run('killall', ['Dock'])
      await sleep(4000)
    },
    bar: async () => (await ask('dock')).top,
    /** Its picture in the Dock */
    restore: (title = MAIN) => ask('restore', { title }),
    light: (which, title = MAIN) => ask('light', { title, which }),
    /** Out of full screen, as ⌃⌘F does: its own buttons are off the screen there */
    leaveFull: (title = MAIN) => ask('leave full screen', { title }),
    async clipboard() {
      const c = await ask('clipboard')
      return { ...c, files: real(c.files) }
    },
    copy: (what) => ask('copy', what),
    /** Copied in a browser's own window (it has to be running), and on to Finder within a tenth of a second */
    copyAndGoOn: (text, from) => ask('copy and go on', { text, from, to: 'Finder' }),
    /** A piece of the screen onto the clipboard, as Ctrl+Shift+Cmd+4 does it, with this program in front */
    shootsWithInFront: async (name) => {
      await ask('to the front', { name })
      await run('screencapture', ['-c', '-x', '-R', '40,40,200,150'])
    },
    folders: async () => (await ask('folders')).folders,
    selected: async () => real((await ask('folders')).selected),
    closeFolders: () => ask('close folders'),
    picker: async () => (await ask('panels')).panels[0] ?? null,
    closePicker: () => ask('close panels'),
    async tray(...path) {
      const { levels, picked } = await ask('tray', { path })
      if (!picked) throw new Error(`“${path.join(' ▸ ')}” isn’t in the menu: ${levels.at(-1).join(', ')}`)
      return levels
    },
    /** Ithmo's shortcut for Send clipboard, ⌃⌥⌘C, wherever the keyboard is */
    shortcut: () => ask('keys', { key: 'c', held: ['control down', 'option down', 'command down'] }),
    /** ⌘Q, wherever the keyboard is */
    quitByKeys: () => ask('keys', { key: 'q', held: ['command down'] }),
    quitInTheDock: () => ask('quit in the dock'),
    /** What the Mac says to every program before it shuts down, restarts or logs out */
    async endsSession() {
      await ask('end session')
      return null
    },
    picture: (file, piece) => run('screencapture', ['-x', ...(piece ? ['-R', [piece.x, piece.y, piece.w, piece.h].map(Math.round).join(',')] : []), file]),
    close() {},
  }
}

export const system = (pid) => (win ? windows() : mac ? macos(pid) : { name: 'the file manager', picture: null, close() {} })
