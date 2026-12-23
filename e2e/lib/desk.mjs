/* A desktop with somebody at work on it, for the pop-up over the desktop (§7.1): another program is in
   front, with a text field in which somebody types all the time; the real mouse; and where Ithmo's
   pop-up really stands, asked of the system. Only of Ithmo's own windows and of that program's.
   On GitHub's computers only, like everything here. */
import { execFile, spawn } from 'node:child_process'
import { createInterface } from 'node:readline'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { promisify } from 'node:util'
import { win } from './app.mjs'
import { sleep, until } from './wait.mjs'

const run = promisify(execFile)
const beside = (file) => fileURLToPath(new URL(file, import.meta.url))

/** The pop-up's window in the page's pixels, and how far the pop-up's lower edge is above its lower edge
    (`WINDOW_W`, `WINDOW_H` and `FOOT` in src-tauri/src/popup/mod.rs) */
const WINDOW = { w: 560, h: 170 }

let built
/** macOS: the program is built once, from bystander.swift */
const program = (t) =>
  (built ??= (async () => {
    const at = join(t.root, 'bystander')
    await run('swiftc', ['-o', at, beside('bystander.swift')], { timeout: 300_000 })
    return at
  })())

export async function desk(t) {
  const { system, page } = t
  const child = win
    ? spawn('powershell.exe', ['-NoProfile', '-NonInteractive', '-ExecutionPolicy', 'Bypass', '-Sta', '-File', beside('bystander.ps1')], { stdio: ['pipe', 'pipe', 'inherit'] })
    : spawn(await program(t), [String(t.pid)], { stdio: ['pipe', 'pipe', 'inherit'] })
  const answers = new Map()
  let ready
  createInterface({ input: child.stdout }).on('line', (line) => {
    const said = JSON.parse(line)
    if (said.ready) ready = said
    else answers.set(said.id, said)
  })
  child.stdin.on('error', () => {})
  let n = 0
  const ask = async (order) => {
    const id = ++n
    child.stdin.write(`${id} ${order}\n`)
    for (let i = 0; i < 1000; i++) {
      const said = answers.get(id)
      if (said) return answers.delete(id) && said
      await sleep(10)
    }
    throw new Error(`the other program didn’t answer: ${order}`)
  }
  await until('the other program is there', () => ready, 60_000)

  const whole = ({ x, y }) => `${Math.round(x)} ${Math.round(y)}`
  const self = {
    /** The program that's worked in: `typed` and what of it arrived (`text`), `front`: it has the keyboard,
        `lost`: how often it lost it, `clicks`: where it was clicked */
    status: () => ask('status'),
    move: (at) => (win ? system.ask('move', { x: Math.round(at.x), y: Math.round(at.y) }) : ask(`move ${whole(at)}`)),
    click: (at) => (win ? system.ask('click', { x: Math.round(at.x), y: Math.round(at.y) }) : ask(`click ${whole(at)}`)),

    /** Somebody goes (back) to work in it, and types from now on */
    async works() {
      if (win) await system.ask('work in', { handle: ready.handle })
      else await system.ask('front', { of: child.pid })
      await until('somebody works in the other program', async () => (await self.status()).front, 10_000)
      await ask('anew')
      await ask('type')
    },
    types: () => ask('type'),
    rests: () => ask('rest'),
    /** Everything that was typed arrived there, and nobody took the keyboard away, not even for a moment */
    async undisturbed() {
      // (what was typed just now may still be on its way)
      const { typed } = await self.status()
      const now = await until('what was typed is there', async () => {
        const s = await self.status()
        return s.text.length >= typed.length && s
      }, 3000).catch(async () => self.status())
      if (!now.text.startsWith(typed)) throw new Error(`${typed.length} letters were typed, and ${now.text.length} arrived in the other program: …${now.text.slice(-20)}, not …${typed.slice(-20)}`)
      if (now.lost || !now.front) throw new Error(`the other program lost the keyboard ${now.lost} times${now.front ? '' : ', and hasn’t got it back'}`)
      return true
    },

    /** The whole screen, and what's at the bottom of it: the upper edge of the taskbar or the Dock when
        it's always out, else the screen's */
    screen: async () => (win ? system.ask('screen') : (await system.ask('screen')).all),
    async floor() {
      const screen = await self.screen()
      const bottom = screen.y + screen.h
      // (hidden, a pixel or two of the taskbar stay)
      if (win) return bottom - (await system.bar()) > 4 ? system.bar() : bottom
      const room = await system.room()
      return Math.min(bottom, room.y + room.h)
    },

    /** Where the pop-up's window is, as the system says it; null when it isn't on screen */
    async window() {
      const all = win
        ? (await system.all()).filter((w) => w.Tool && w.Visible).map((w) => ({ x: w.X, y: w.Y, w: w.W, h: w.H }))
        : (await ask('windows')).windows
      return all.find((w) => Math.abs(w.w / w.h - WINDOW.w / WINDOW.h) < 0.02 && w.w >= WINDOW.w) ?? null
    },
    /** The pop-up as somebody sees it now: what it says, and where it and its keys are on the screen.
        Null: there's none */
    async pop() {
      const at = await self.window()
      if (!at) return null
      // (its page may not be there yet, the first time)
      const pop = await page.askIn('popup', 'pop').catch((e) => ({ unread: e.message }))
      self.last = { window: `${at.w} × ${at.h} at ${at.x}, ${at.y}`, page: pop }
      if (!pop || pop.unread) return null
      const s = at.w / WINDOW.w
      const on = (b) => ({ x: at.x + b.x * s, y: at.y + b.y * s, w: b.w * s, h: b.h * s })
      return { ...pop, scale: s, box: on(pop.box), keys: pop.keys.map((k) => ({ ...k, ...on(k) })) }
    },
    /** What there is of it now, for whoever looks for the reason when it isn't seen: Ithmo's windows, and
        what its page says of itself */
    async whatever() {
      const windows = win ? (await system.all()).map((w) => `${w.Title || w.Class} ${w.Visible ? 'shown' : 'hidden'}${w.Tool ? ' tool' : ''} ${w.W} × ${w.H} at ${w.X}, ${w.Y}`) : (await ask('windows')).windows.map((w) => JSON.stringify(w))
      const its = await page.askIn('popup', 'pop').catch((e) => e.message)
      const says = await page.driver.execIn('popup', 'return [document.visibilityState, document.body.innerText.slice(0, 200), window.__e2e?.frames?.length].join(" / ")').catch((e) => e.message)
      return `windows: ${windows.join('; ')} — its page: ${JSON.stringify(its)}; ${says}`
    },
    /** The frames since then on which this showed (`film` in inpage.mjs) */
    async frames(title, since) {
      const all = (await page.askIn('popup', 'frames')) ?? []
      return all.filter((f) => f.at >= since && (title instanceof RegExp ? title.test(f.title) : f.title === title))
    },
    film: () => page.askIn('popup', 'film'),

    async close() {
      child.stdin.write(`${++n} quit\n`)
      await sleep(300)
      child.kill()
    },
  }
  return self
}

export const middle = (box) => ({ x: box.x + box.w / 2, y: box.y + box.h / 2 })
