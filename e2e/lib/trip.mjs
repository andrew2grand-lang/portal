/* Everything the walk works with, made once: Ithmo's window, the other computers (each with a
   network of its own in front of it, to slow down and to cut), the system, the files, the books. */
import { mkdirSync, mkdtempSync, realpathSync, writeFileSync } from 'node:fs'
import { homedir, tmpdir } from 'node:os'
import { join } from 'node:path'
import { endAtOnce, lastLook, mac, running, startAgain, startWithWayIn, win } from './app.mjs'
import { Checks } from './checks.mjs'
import { Files } from './files.mjs'
import { Ledger } from './keys.mjs'
import { Page } from './page.mjs'
import { Peer } from './peer.mjs'
import { relay } from './relay.mjs'
import { knock, remote } from './remote.mjs'
import { system } from './system.mjs'
import { until } from './wait.mjs'
import { webdriver } from './webdriver.mjs'

const OVER = ['done', 'failed', 'declined', 'cancelled']

export class Trip {
  #end = []
  #pictures = 0
  #peers = []
  /** macOS: the process of Ithmo's that the test started. (Elsewhere its driver does.) */
  #child
  #driver

  constructor({ app, peerProgram, pictures, expected }) {
    this.app = app
    this.peerProgram = peerProgram
    this.pictures = pictures
    // (the long name: Windows calls its temporary folder RUNNER~1)
    this.root = realpathSync.native(mkdtempSync(join(tmpdir(), 'ithmo-e2e-')))
    this.received = join(this.root, 'Arrivals')
    for (const dir of [this.received, pictures]) mkdirSync(dir, { recursive: true })
    this.ledger = new Ledger()
    this.ledger.calls('<this computer>', ['this PC', 'this Mac', 'this computer'])
    this.ledger.calls('<file manager>', ['File Explorer', 'Finder'])
    this.files = new Files(join(this.root, 'files'), this.ledger)
    this.checks = new Checks({ expected, failed: (title) => this.picture(title) })
    this.check = this.checks.check.bind(this.checks)
  }

  /** Starts Ithmo, the way in to its page, and what asks the system */
  async begin() {
    if (!win && !mac) {
      // (what every desktop there has and GitHub's bare computer doesn't: a Downloads folder)
      const [config, downloads] = [process.env.XDG_CONFIG_HOME ?? join(homedir(), '.config'), join(homedir(), 'Downloads')]
      for (const dir of [config, downloads]) mkdirSync(dir, { recursive: true })
      writeFileSync(join(config, 'user-dirs.dirs'), 'XDG_DOWNLOAD_DIR="$HOME/Downloads"\n')
    }
    this.#end.push(() => this.#child?.kill('SIGKILL'))
    this.#end.push(() => this.#driver?.close())
    await this.#start((way) =>
      this.check('The test’s own way in turns away whoever doesn’t know the token', async () => {
        const order = JSON.stringify({ id: 1, window: 'main', script: '"in"' })
        for (const said of [`${'0'.repeat(64)}\n${order}\n`, `${way.token.slice(0, 63)}\n${order}\n`, `${order}\n`, 'GET / HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n']) {
          const heard = await knock(way.port, said)
          if (heard) throw new Error(`it answered: ${heard.slice(0, 200)}`)
        }
      }),
    )
    this.page = new Page(this.#driver, this.ledger)
    this.system = await system(this.#child?.pid)
    // Who has the keyboard is Ithmo's to say: nobody asks the system what's in front. (On Windows the
    // framework says no as soon as the keyboard is in the page, and there it nearly always is)
    this.system.focused = win ? async () => lastLook().startsWith('in front') : async () => (await this.page.ownWindow('main'))?.front === true
    this.#end.push(() => this.system.close())
    const { tray } = this.system
    if (tray) this.system.tray = async (...path) => this.ledger.menu('Beside the clock', await tray.apply(this.system, path), path, this.checks.now)
    await this.#ready()
    if (this.system.window) {
      const { w, h } = await this.system.window()
      console.log(`(the window is ${w} × ${h})`)
    }
  }

  /** `before`: macOS, with the way in, before anybody uses it */
  async #start(before = async () => {}) {
    if (!mac) return (this.#driver = await webdriver(this.app))
    const { child, way } = await startWithWayIn(this.app)
    this.#child = child
    await before(way)
    this.#driver = await remote(way)
  }
  async #ready() {
    await until('the page is there', async () => (await this.page.text()).length > 20, 60_000)
    await until('the core answers', async () => (await this.page.me())?.id, 60_000)
    if (this.system.window) await until('its window is on screen', () => this.shown(), 30_000)
  }

  /** macOS: the process that the test started */
  get pid() {
    return this.#child?.pid
  }

  /** It ends from one moment to the next, and somebody starts it again */
  crash = () => this.#anew(() => endAtOnce(this.app))
  /** Somebody quits it, and starts it again later. (`meanwhile`: what happens until then) */
  quitAndStart = (meanwhile) => this.#anew(() => this.system.tray('Quit Ithmo'), meanwhile)
  /** …it ends in this way */
  endAndStart = (end) => this.#anew(end)
  async #anew(end, meanwhile = async () => {}) {
    await end()
    await until('it isn’t running any more', () => !this.running(), 15_000)
    await meanwhile()
    await this.#driver.close()
    await this.#start()
    this.page.through(this.#driver)
    this.system.anew?.(this.#child?.pid)
    await this.#ready()
  }

  /** With the window made lower than Ithmo opens it, as by pushing its lower edge up */
  async low(fn, height = 600) {
    const inside = () => this.page.exec('return innerHeight')
    const before = await inside()
    const by = (px) => (this.system.lower ?? this.#driver.lower)(px)
    await by(before - height)
    try {
      await until('the window is low', async () => Math.abs((await inside()) - height) < 4)
      return await fn()
    } finally {
      await by(height - before)
      await until('the window is as high as it was', async () => Math.abs((await inside()) - before) < 4)
    }
  }

  /** Has this build a clipboard? (Not on Linux, where nobody's Ithmo runs.) */
  clipboard = win || mac

  /** One more computer on this one's loopback, with its own line to it */
  async computer(name, more) {
    this.ledger.calls('<computer>', [name])
    const line = await relay()
    this.#end.push(() => line.close())
    const at = join(this.root, name)
    const dirs = { data: join(at, 'data'), receive: join(at, 'received') }
    for (const dir of Object.values(dirs)) mkdirSync(dir, { recursive: true })
    const peer = await Peer.start(this.peerProgram, { name, toldPort: line.port, ...dirs, more })
    this.#end.push(() => peer.quit())
    this.#peers.push(peer)
    line.to = peer.port
    return Object.assign(peer, { line, address: `127.0.0.1:${line.port}` })
  }

  /** Does it run? Asked of the system */
  running = () => running(this.app)

  /** Ithmo is started once more while it runs (a double click, "Send with Ithmo") */
  again = (...args) => startAgain(this.app, args)

  /** Files for the send list, as File Explorer and Finder hand them over */
  handOver = (...paths) => this.again('--send', ...paths)

  /** How this computer sees that one now */
  async peer(who) {
    return (await this.page.snap()).peers.find((p) => p.id === who.id)
  }
  /** The transfer with it that's on screen (the newest) */
  async transfer(who) {
    return (await this.page.snap()).transfers.filter((x) => x.peerId === who.id).at(-1)
  }

  /** Ithmo is the program in front: what it has to say is in its window then, and not in the pop-up */
  async front() {
    const { system } = this
    const isFront = async () => (await system.window()).front
    if (!system.window || (await isFront())) return
    await this.again()
    // (Windows doesn't let every program come in front: its key on the taskbar always does)
    if (!(await until('it comes in front', isFront, 3000).catch(() => false)) && system.taskbar) await system.taskbar()
    await until('Ithmo is in front', isFront)
  }

  async shown() {
    return this.system.window ? (await this.system.window())?.shown : true
  }

  /** To one of the places at the top, without a word about it (that the keys work is a check of its own) */
  async go(name, heading) {
    await until(`“${name}” is up`, async () => {
      if (await this.page.on(heading).catch(() => false)) return true
      const key = await this.page.has({ name, place: 'Places' })
      if (key) await this.page.tidy(key)
      else await this.page.key('Escape')
      return false
    })
  }

  /** Settings, at this tab (or at Advanced or About), without a word about it either */
  async settings(at = 'General') {
    const { page } = this
    const pages = ['Advanced', 'About']
    const deeper = pages.includes(at)
    await until(`Settings is up, at ${at}`, async () => {
      const now = await page.heading()
      if (now === at) return true
      // (what's in the way is a dialog that a check left open)
      const step = async (want) => {
        const key = await page.has(want)
        if (!key) return page.key('Escape')
        await page.tidy(key)
        // (on a slow computer the page follows later: the gear pressed twice would close it again)
        if (want.role !== 'tab') await until('the page follows', async () => (await page.heading()) !== now, 1500).catch(() => {})
      }
      if (pages.includes(now)) await step('Back')
      else if (now !== 'Settings') await step({ name: 'Settings', place: 'Title bar' })
      else {
        const tab = { name: deeper ? 'General' : at, role: 'tab' }
        if ((await page.has(tab))?.on) {
          if (!deeper) return true
          await step({ name: at, role: 'button' })
        } else await step(tab)
      }
      return false
    })
  }

  /** Nothing under way any more, and nobody waits for an answer */
  async clear() {
    await until('nothing is under way', async () => {
      const { transfers, pairing } = await this.page.snap()
      for (const { id, phase, direction } of transfers) {
        const how = OVER.includes(phase) ? 'dismiss' : phase === 'offered' && direction === 'in' ? 'decline' : 'cancel'
        await this.page.invoke(`portal_${how}`, { transferId: id })
      }
      if (pairing) await this.page.invoke('portal_pairing', { action: { type: pairing.failed || pairing.step === 'paired' ? 'dismiss' : 'cancel' } })
      return !transfers.length && !pairing
    }, 20_000)
  }

  /** The big window is on screen, and nothing under way. (In that order: while files wait for an
      answer, Ithmo started once more shows the small window) */
  async show() {
    await this.clear()
    if (await this.shown()) return
    await this.again()
    await until('the window is on screen', () => this.shown())
  }

  /** Back to where everything starts: the Send screen, nothing open, nothing under way. After a
      check that failed halfway, the next one still finds its way. */
  async home(screen = /^Send to /) {
    const { page } = this
    await this.show()
    await until(
      'the Send screen is up',
      async () => {
        // (a note that a check has left there would lie over the keys of the next)
        if (await page.note()) {
          await page.look()
          await page.dismissPopup()
          return false
        }
        if (screen.test(await page.heading())) return true
        const way = (await page.has({ name: 'Clear' })) ?? (await page.has({ name: 'Send', place: 'Places' })) ?? (await page.has({ name: /^(Done|Back)$/, place: /^(Settings|Advanced|About)$/ }))
        if (way) await page.tidy(way)
        else await page.key('Escape')
        return false
      },
      20_000,
    )
    // (its keys count also when nothing is pressed here this time)
    await page.look()
  }

  /** What the screen looked like, the words on it and its keys, what Ithmo's core has and said last, and what the
      other computers said last, for whoever looks for the reason */
  async picture(title) {
    if (!this.page) return
    const file = join(this.pictures, `${String(++this.#pictures).padStart(2, '0')} ${title.replace(/[^\p{L}\p{N} ,-]+/gu, '').slice(0, 90)}`)
    const words = await this.page.text().catch((e) => `the page didn’t answer: ${e.message}`)
    const keys = await this.page.keys().catch(() => [])
    const core = await this.core().catch((e) => `the core didn’t answer: ${e.message}`)
    writeFileSync(`${file}.txt`, `${words}\n\n---- keys\n${keys.map((k) => `${this.ledger.id(k)}${k.off ? '  greyed out' : ''}${k.by ? `  under ${k.by}` : ''}`).join('\n')}\n\n---- the core\n${core}\n`)
    for (const { name, said } of this.#peers) writeFileSync(`${file}, ${name}.txt`, `${said.slice(-120).join('\n')}\n`)
    if (this.page.driver.picture) await this.page.driver.picture().then((png) => writeFileSync(`${file}.png`, png), () => {})
    if (this.system.picture) await this.system.picture(`${file}, screen.png`).catch((e) => console.log(`    (no picture of the screen: ${e.message.split('\n')[0]})`))
  }

  /** What's under way or on the screen, as the core has it, and the last lines of its story */
  async core() {
    const [{ transfers }, lines] = [await this.page.snap(), await this.page.invoke('portal_logs')]
    return [
      ...transfers.map((x) => `${x.id} ${x.direction} ${x.phase} ${x.shown ?? ''} ${x.bytes} of ${x.totalBytes}`),
      ...lines.slice(-60).map(({ type: _, ...line }) => Object.values(line).join('  ')),
    ].join('\n')
  }

  async end() {
    for (const step of this.#end.reverse()) await Promise.resolve(step()).catch((e) => console.log(`(at the end: ${e.message})`))
  }
}
