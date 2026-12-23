/* The window's own three buttons (brief §12.4), after every way the window can appear: each one is
   pressed, and the system is asked what became of the window. On Windows they're the page's; on a
   Mac the real traffic lights, pressed from outside. */
import { mac, win } from '../lib/app.mjs'
import { sleep, until } from '../lib/wait.mjs'

const LIGHTS = { Minimise: ['AXMinimizeButton'], Maximise: ['AXFullScreenButton', 'AXZoomButton'], Close: ['AXCloseButton'] }

async function press(t, name, what, happened) {
  if (win) return t.page.press({ name, place: 'Title bar' }, what, happened)
  const key = { place: 'Title bar', name, role: 'button' }
  t.ledger.saw([key], await t.page.heading())
  await t.system.light(LIGHTS[name])
  await until(`pressing “Title bar · ${name}”: ${what}`, happened)
  t.ledger.checked(key, what)
}

const does = {
  async Minimise(t) {
    await press(t, 'Minimise', 'the window goes to the taskbar or the Dock', async () => {
      const w = await t.system.window()
      return w.minimised && (mac || w.onTaskbar)
    })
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

/** `appears`: the way it comes on screen, from a closed window. None: it's there already. */
export async function ownButtons(t, how, appears) {
  if (!win && !mac) return
  for (const [name, test] of Object.entries(does)) {
    await t.check(`${name}, ${how}`, async () => {
      if (appears) {
        // Started once more it's shown the plain way, whatever became of it before
        await t.clear()
        await t.again()
        await until('the window is on screen', () => t.shown())
        await does.Close(t)
        await appears()
        await until(`the window comes on screen ${how}`, () => t.shown(), 15_000)
      }
      await test(t)
    })
  }
  await t.clear()
  await t.again()
  await until('the window is on screen', () => t.shown())
}

/** Every other way a closed window comes on screen */
export async function appearing(t) {
  const { page, studio, files } = t
  const from = () => studio.send(files.file('somebody knocks.txt'))
  const taken = (value) => page.invoke('portal_set_incoming', { peerId: studio.id, value })
  await ownButtons(t, 'after files were offered while it was closed', from)
  await taken('always')
  await ownButtons(t, 'after files arrived while it was closed', from)
  await taken('ask')
  await ownButtons(t, 'after “Send with Ithmo” while it was closed', () => t.handOver(files.file('handed over.txt')))
  await ownButtons(t, 'after Ithmo was started again while it was closed', () => t.again())
  await t.home()
}

/** Closed, as with its own button */
export const closeWindow = (t) => does.Close(t)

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
