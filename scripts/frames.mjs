// One thing on screen at a time, always in one place (Mission 11 §1.4).
//
// The owner's recordings showed what stills can't: tips that slide in from the right and stretch,
// a send that jumps through four screens when a file is added, two screens side by side for the
// length of an animation (Mission 10 §1.1). So this makes those things happen in the real window,
// against the mock core, and records EVERY animation frame: the stage's screens, the notes, the
// menus, popovers and sheets (each under its own name, a `data-…` attribute) and what stands in the
// window (titles, lines, keys, tiles, the progress bar), with place, size and opacity. Each step of
// a case is judged from the last frame before it to the next still one (frame-judge.mjs):
//   1. two screens, or two notes, are never both there for longer than one cross-fade (250 ms);
//   2. what's there before and after keeps its x and its width, held against where it rests, and
//      what comes or goes does so in its place ("tile moved", "orb moved", "part moved"; what may
//      move after all: MAY_MOVE, below);
//   3. from one screen to another there's no third one, and where a send should stay one screen
//      (`stays`) no other comes at all;
//   4. what a step expects is there at the end of it, and what it closes is gone.
// Text is where its words are, not the box around them; with other words it's another thing.
// And as before (Mission 10 §1.1), while it records:
//   5. the card (the stage's white card) may change size in the frame a new screen comes, never
//      after it, and every screen in it, the one leaving too, fills it exactly.
//
// The mock says what happens through `window.__mock` (src/dev/mockHandle.ts): a drop and a return,
// a transfer's end, a second computer.
//
// Half the runs have the page's CSP the way Tauri writes it at build time when index.html holds an
// inline <style> (a nonce in style-src, which makes browsers ignore 'unsafe-inline'). That was what
// put two screens side by side: motion's popLayout pins the leaving screen with a <style> it adds
// while running, and that CSP blocks it. The layout must not depend on it.
//
// Usage: node scripts/with-dev-server.mjs scripts/frames.mjs [--engine=chromium|webkit|msedge|chrome]
//   [--os=mac,win] [--part=1/4] [--only=case,case] [--jobs=4]
// Each case runs four times: both skins at both sizes, light and dark, with and without that CSP,
// paired so that each of the four is there twice (the geometry depends on none of them together).
// On this Mac: --engine=chrome (the installed Chrome) or --engine=webkit; no browser is downloaded.
import { chromium, webkit } from 'playwright'
import { judge, longestGap } from './frame-judge.mjs'
import { ledger, partOf } from './known-failures.mjs'

const arg = (name, fallback) => process.argv.find((a) => a.startsWith(`--${name}=`))?.slice(name.length + 3) ?? fallback
const base = process.env.PORTAL_URL ?? 'http://localhost:5180/'
const oses = arg('os', 'mac,win').split(',')
const engine = arg('engine', 'chromium')
const only = arg('only', '')
const jobs = Number(arg('jobs', '4'))

/** The default window and the smallest one, each run with the other theme and the other CSP */
const RUNS = [
  { os: 'mac', size: [552, 780], theme: 'light', csp: false },
  { os: 'mac', size: [420, 560], theme: 'dark', csp: true },
  { os: 'win', size: [552, 780], theme: 'dark', csp: true },
  { os: 'win', size: [420, 560], theme: 'light', csp: false },
]

/** What may change its place or its width, because the brief asks for it, and only in the steps
    that name it (`mayMove`). Nothing else may. */
const MAY_MOVE = {
  /** §3.3: Show all folds the percentage, the orb and the numbers into one line above the bar; Hide unfolds them */
  meter: '[data-meter] *',
  /** §6: from its second line on the text on the Shelf has the whole width, and the arrows stand at the other end of the keys' row */
  writing: 'textarea[aria-label="Text to keep"], button[aria-label="Open as a page"]',
  /** §3.2, §2.8: the keys at the foot, when there are others: Cancel's question, somebody else's pause (Cancel alone) */
  keys: '[data-main-keys] button',
}

/* ---- The cases ------------------------------------------------------------- */

const FILES = ['Harbour at dusk.jpg', 'Budget 2027.xlsx', 'Site photos']
const key = (p, name) => p.getByRole('button', { name, exact: true }).first()
const press = (t, name) => t.change(name, () => key(t.page, name).click())

/** Each tab in turn, each to rest */
const tabs = async (t, ...names) => {
  for (const name of names) await press(t, name)
}

/** Files are added to a send: dropped anywhere on the window. That's all it takes (§3.2) */
const addFiles = (t) => t.mock('dropFiles', FILES)
/** …and they're there, in the send's own line */
const added = (t) => t.page.getByText('3 more items', { exact: true }).waitFor({ timeout: 3000 })

/** Opens something, and closes it with Esc */
const openClose = async (t, thing, open) => {
  await t.change(`“${thing.name}” opens`, open, { expects: thing })
  await t.change(`“${thing.name}” closes`, () => t.page.keyboard.press('Escape'), { gone: thing })
}
const note = (name) => ({ kind: 'note', name })
const menu = (name) => ({ kind: 'menu', name })
const popover = (name) => ({ kind: 'popover', name })
const sheet = { kind: 'sheet', name: 'shown-as' }
const report = { kind: 'sheet', name: 'report' }
/** What the keyboard is on: a key's or a box's name */
const focused = (t) => t.page.evaluate(() => (document.activeElement?.getAttribute('aria-label') ?? document.activeElement?.labels?.[0]?.textContent ?? document.activeElement?.textContent ?? '').trim())
const same = (what, is, wanted) => {
  if (JSON.stringify(is) !== JSON.stringify(wanted)) throw new Error(`${what}: ${JSON.stringify(is)}, not ${JSON.stringify(wanted)}`)
}
/** The tip has come (or didn't, in a good while: then the step says so) */
const tipComes = (t, name) => t.page.waitForSelector(`[data-note="${name}"]`, { timeout: 3000 }).catch(() => {})
const noteComes = tipComes
/** Puts a tip away with its × */
const putAway = async (t, name) => {
  await tipComes(t, name)
  await t.page.locator(`[data-note="${name}"]`).getByRole('button', { name: 'Dismiss' }).click()
}
/** Opens one place, and the next the moment the first one's tip is there. In the page itself, so that
    no computer is too slow for it */
const hurry = (t, first, next) =>
  t.page.evaluate(
    ([first, next]) =>
      new Promise((done) => {
        const open = (name) => [...document.querySelectorAll('button')].find((b) => b.textContent.trim() === name).click()
        const look = () => {
          if (!document.querySelector('[data-note]')) return requestAnimationFrame(look)
          open(next)
          done()
        }
        open(first)
        look()
      }),
    [first, next],
  )
/** Right-clicks a list's first row, where it shows one (the smallest window has no Recent) */
const rowMenu = async (t, list) => {
  const row = t.page.locator(list).first()
  if (await row.isVisible()) await openClose(t, menu('right-click'), () => row.click({ button: 'right' }))
}

// [name, mock scenario and query, steps, options]. Options: `tips`: first-time tips show (otherwise
// they've been seen, so that none comes or goes by the clock in a case about something else);
// `ready`: what to wait for instead of the stage's card.
const CASES = [
  // Every screen change of the window
  ['tabs', 'online&devices=2', (t) => tabs(t, 'Clipboard', 'Shelf', 'Send', 'Shelf', 'Clipboard', 'Send')],
  ['tabs-quick', 'online&devices=2', async (t) => {
    // (so quickly that the screen asked for just before can still be on its way)
    let before
    for (const [name, screen] of [['Clipboard', 'clipboard'], ['Shelf', 'shelf'], ['Send', 'idle'], ['Clipboard', 'clipboard']]) {
      await t.change(name, () => key(t.page, name).click(), { quick: 120, via: before })
      before = screen
    }
    await t.change('at rest', () => {})
  }],
  ['transfer-tabs', 'sending&long=1&devices=2', (t) => tabs(t, 'Clipboard', 'Send', 'Shelf', 'Send')],
  ['reconnecting-tabs', 'reconnecting-in&devices=2', (t) => tabs(t, 'Shelf', 'Send', 'Clipboard', 'Send')],
  ['offer-accept', 'offer-in&devices=2', async (t) => {
    await press(t, 'Accept')
    await t.mock('set', { bytes: 600_000_000 })
    await t.change('it arrives', () => t.page.waitForSelector('[data-stage-view*="-done-"]', { timeout: 8000 }))
  }],
  ['instant', 'instant&devices=2', (t) =>
    t.change('Accept, and it was there at once', () => key(t.page, 'Accept').click().then(() => t.page.waitForSelector('[data-stage-view*="-done-"]', { timeout: 8000 })), { via: 'way-in-' })],
  ['done', 'done-in&devices=2', (t) => tabs(t, 'Clipboard', 'Send')],
  // What Received asks (§4.5, §8.2): one screen all along, whatever is pressed; its lists in a card
  ['done-many', 'done-many&devices=2', async (t) => {
    const pick = (name) => t.page.getByRole('radio', { name, exact: true }).click()
    await t.change('loose', () => pick('Leave them loose'), { stays: true })
    await t.change('and together again', () => pick('Keep them together'), { stays: true })
  }],
  ['done-first', 'done-first&devices=2', async (t) => {
    const pick = (name) => t.page.getByRole('radio', { name, exact: true }).click()
    await t.change('in the Ithmo folder', () => pick('Ithmo folder'), { stays: true })
    await t.change('a new one each time', () => pick('New folder each time'), { stays: true })
  }],
  ['left-out', 'done-in&devices=2', (t) => openClose(t, { kind: 'sheet', name: 'left-out' }, () => key(t.page, 'Show the 2 items left out').click())],
  // Files come from the cloud first, and then they're sent (Mission 12 §36): one screen, nothing moves; the same there
  ['cloud-then-send', 'from-cloud&still=1&devices=2', async (t) => {
    const all = { place: 'icloud', files: 27, of: 27, bytes: 58_800_000, total: 58_800_000, added: false }
    await t.change('they’re here, and the send begins', () => t.mock('set', { fromCloud: { ...all, over: true } }), { stays: true, mayMove: ['keys'] })
    await t.change('it goes', () => t.mock('set', { bytes: 20_000_000 }), { stays: true })
  }],
  ['cloud-then-receive', 'from-cloud-in&still=1&devices=2', async (t) => {
    await t.change('they come', () => t.mock('set', { fromCloud: null, bytes: 2_000_000 }), { stays: true, mayMove: ['keys', 'meter'] })
  }],
  ['settings', 'online&devices=2', (t) => tabs(t, 'Settings', 'Advanced', 'Back', 'Done', 'History', 'History')],
  ['help', 'online&devices=2', (t) => tabs(t, 'Settings', 'Help')],
  ['details', 'sending&long=1&devices=2', (t) => tabs(t, 'Details', 'Details')],
  ['pairing', 'nearby', async (t) => {
    await press(t, 'Pair')
    await t.change('its code shows there', () => t.page.waitForTimeout(1600))
  }],
  ['searching', 'searching', (t) => t.change('it looks', () => t.page.waitForTimeout(900))],
  // Mission 10 §10: Ready to send as a grid appears, its thumbnails arrive, items go
  ['ready-grid', 'online&devices=2&pick=mixed', async (t) => {
    await press(t, 'Add files')
    await t.change('it counts, and the pictures come', () => t.page.waitForTimeout(2200))
  }],
  ['ready-grid-remove', 'online&devices=2&pick=mixed', async (t) => {
    await press(t, 'Add files')
    await t.change('it counts, and the pictures come', () => t.page.waitForTimeout(2200))
    for (let i = 0; i < 3; i++) await t.change('one goes', () => t.page.locator('button[aria-label^="Remove "]').first().click({ force: true }))
  }],
  ['ready-grid-many', 'online&devices=2&pick=many', async (t) => {
    await press(t, 'Add files')
    await t.change('it counts, and the pictures come', () => t.page.waitForTimeout(2400))
  }],
  ['ready-grid-tabs', 'online&devices=2&pick=mixed', async (t) => {
    await press(t, 'Add files')
    await t.change('it counts, and the pictures come', () => t.page.waitForTimeout(1800))
    await tabs(t, 'Clipboard', 'Send', 'Shelf', 'Send')
  }],
  ['ready-list', 'online&devices=2&pick=mixed&ready=list', async (t) => {
    await press(t, 'Add files')
    await t.change('it counts', () => t.page.waitForTimeout(2200))
  }],
  ['launch', 'online&devices=2', async () => {}],

  // The notes at the bottom (§8.1): the first time each place opens, one at a time, in one place
  ['first-tip', 'online&devices=2&history=0', (t) => t.change('the tip of somebody who has sent nothing yet', () => tipComes(t, 'tip-send'), { expects: note('tip-send') }), { tips: true }],
  ['tips', 'online&devices=2', async (t) => {
    await putAway(t, 'tip-send')
    await t.change('Clipboard, and its tip', () => key(t.page, 'Clipboard').click().then(() => tipComes(t, 'tip-clipboard')), { expects: note('tip-clipboard') })
    await t.change('it goes', () => putAway(t, 'tip-clipboard'), { gone: note('tip-clipboard') })
    await t.change('Shelf, and its tip', () => key(t.page, 'Shelf').click().then(() => tipComes(t, 'tip-shelf')), { expects: note('tip-shelf') })
  }, { tips: true }],
  // Its × puts it away, whatever else goes on in the window; doing what it says does too; any other press doesn't
  ['tip-put-away', 'online&devices=2&shelf=1', async (t) => {
    await key(t.page, 'Shelf').click()
    await tipComes(t, 'tip-shelf')
    await t.page.waitForTimeout(1000)
    await t.page.keyboard.press('Shift')
    await t.change('its ×, right after some news from the core', async () => {
      await t.mock('renew')
      await t.page.waitForTimeout(150) // (the window is drawn with it, and sooner than anybody presses)
      await putAway(t, 'tip-shelf')
    }, { gone: note('tip-shelf') })
  }, { tips: true }],
  ['tip-replaced', 'online&devices=2', (t) =>
    t.change('Clipboard, then Shelf in a hurry', () => hurry(t, 'Clipboard', 'Shelf').then(() => tipComes(t, 'tip-shelf')), { via: 'clipboard', expects: note('tip-shelf'), gone: note('tip-clipboard') }), { tips: true }],
  ['note-over-tip', 'online&devices=2', async (t) => {
    await key(t.page, 'Shelf').click()
    await tipComes(t, 'tip-shelf')
    await t.still()
    await t.change('“Not shared” takes its place', () => t.mock('copyPrivate').then(() => noteComes(t, 'clipboard')), { expects: note('clipboard'), gone: note('tip-shelf') })
  }, { tips: true }],
  // What failed or needs a decision (§7.2): it comes in its place, says more in it, and goes; the next comes when
  // the one before has gone
  ['note', 'online&devices=2&clip=private', async (t) => {
    await key(t.page, 'Clipboard').click()
    await t.still()
    await t.change('it comes', () => key(t.page, 'Send clipboard').click().then(() => noteComes(t, 'clipboard')), { expects: note('clipboard') })
    await t.mock('copyAgain')
    await t.change('a key is refused: why is said in its line', () => key(t.page, 'Send anyway').click(), { expects: note('clipboard') })
    await t.change('its × closes it', () => key(t.page, 'Dismiss').click(), { gone: note('clipboard') })
  }],
  ['note-next', 'online&devices=2', async (t) => {
    await t.change('three at once: the first comes', () => t.mock('note', 'stopped').then(() => t.mock('note', 'shelf_full')).then(() => t.mock('note', 'arrived-one')).then(() => noteComes(t, 'stopped')), { expects: note('stopped') })
    await t.change('the next, when it’s closed', () => key(t.page, 'Dismiss').click().then(() => noteComes(t, 'shelf')), { expects: note('shelf'), gone: note('stopped') })
    await t.change('a newer one about the same takes its place', () => t.mock('note', 'shelf_full'), { expects: note('shelf') })
  }],
  // It stays while the screens change under it; where another screen has its keys there, it goes and comes again beside them
  ['note-tabs', 'online&devices=2&clip=history&shelf=1', async (t) => {
    await t.mock('copyPrivate')
    await noteComes(t, 'clipboard')
    await tabs(t, 'Clipboard', 'Shelf', 'Send', 'Settings', 'Done')
  }],
  ['note-over-send', 'sending&long=1&devices=2', async (t) => {
    await t.change('it comes over a send', () => t.mock('copyPrivate').then(() => noteComes(t, 'clipboard')), { stays: true, expects: note('clipboard') })
    await t.change('Cancel asks first', () => key(t.page, 'Cancel').click(), { stays: true, mayMove: ['keys'], expects: note('clipboard') })
    await t.change('Keep sending', () => key(t.page, 'Keep sending').click(), { stays: true, mayMove: ['keys'], expects: note('clipboard') })
  }],
  // …the questions above the stage: the next one when the first is answered
  ['asks-in-turn', 'online&devices=3', async (t) => {
    await t.change('the first question', () => t.mock('asks'))
    await t.change('the next one takes its place', () => key(t.page, 'Not now').click())
  }],
  // …the update's line, in the same place
  ['update-notice', 'online&update=failed&devices=2', (t) => t.change('OK puts it away', () => key(t.page, 'OK').click(), { gone: { kind: 'notice', name: 'update' } })],
  // …and good news: a note like the others (Mission 12, item 33), then the next
  ['messages', 'online&devices=2&clip=history', async (t) => {
    await key(t.page, 'Clipboard').click()
    await t.still()
    const first = { kind: 'note', name: 'said' }
    await t.change('a message', () => key(t.page, 'Copy').click(), { expects: first })
    await t.change('the next one takes its place', () => key(t.page, 'Send clipboard').click(), { expects: first })
  }],

  // A send is one screen until it ends (§3.1). Files are added to it, whatever it's doing
  ['add-while-sending', 'sending&long=1&devices=2', async (t) => {
    await t.mock('tickOnly')
    await t.change('three more', () => addFiles(t).then(() => added(t)), { stays: true })
    await t.change('three more than that', () => addFiles(t).then(() => t.page.getByText('6 more items', { exact: true }).waitFor({ timeout: 3000 })), { stays: true })
    // (Mission 12 §17: a second press, as on the Shelf)
    const off = () => t.page.getByRole('button', { name: /^Remove the \d+ added items/ })
    await t.change('× asks for a second press', () => off().click(), { stays: true })
    await t.page.waitForTimeout(500)
    await t.change('they’re taken off', () => off().click(), { stays: true })
  }],
  ['add-while-reconnecting', 'sending&long=1&devices=2', async (t) => {
    await t.mock('tickOnly')
    await t.mock('drop')
    await t.still()
    await t.change('three more', () => addFiles(t).then(() => added(t)), { stays: true })
  }],
  ['add-while-paused', 'paused-here&devices=2', async (t) => {
    await t.mock('tickOnly')
    await t.change('three more', () => addFiles(t).then(() => added(t)), { stays: true })
  }],
  // The connection goes, and is there again
  ...['reconnecting', 'looking', 'asleep', 'closed', 'offline'].map((as) => [
    `drop-${as}`,
    'sending&long=1&devices=2',
    async (t) => {
      await t.change('the connection goes', () => t.mock('drop', as), { stays: true })
      await t.change('it’s back', () => t.mock('back'), { stays: true })
    },
  ]),
  ['drop-receiving', 'receiving&long=1&devices=2', async (t) => {
    await t.change('the connection goes', () => t.mock('drop'), { stays: true })
    await t.change('it’s back', () => t.mock('back'), { stays: true })
  }],
  ['drop-blip', 'sending&long=1&devices=2', (t) => t.change('gone and back within two seconds', () => t.mock('blip'), { stays: true })],
  // Everything the send had is there: what was added goes on with it, or follows as a transfer of its
  // own (an older version there, somebody who's asked each time). One send either way, on both sides
  ['added-list', 'added&long=1&still=1&devices=2', async (t) => {
    await t.change('Show', () => key(t.page, 'Show what was added').click(), { stays: true, mayMove: ['meter'] })
    await t.change('Hide', () => key(t.page, 'Hide what was added').click(), { stays: true, mayMove: ['meter'] })
  }],
  ['added-joins', 'added&long=1&devices=2', (t) => t.change('what was added goes on with it', () => t.mock('joins'), { stays: true })],
  ['added-follows', 'added&long=1&devices=2', (t) => t.change('what was added follows it', () => t.mock('follows'), { stays: true })],
  ['added-follows-in', 'receiving&long=1&devices=2', async (t) => {
    await t.change('more is coming, says the other side', () => t.mock('set', { added: { items: 3, files: 3, bytes: 6e9, asks: false }, totalBytes: 70e9 }), { stays: true })
    await t.change('it comes', () => t.mock('follows'), { stays: true })
  }],
  // It's offered, nobody has answered for a second, then somebody does: the same screen all along
  ['unanswered', 'offering&devices=2', async (t) => {
    await t.change('nobody has answered yet', () => t.mock('set', { unanswered: true }), { stays: true })
    await t.change('somebody accepts', () => t.mock('set', { unanswered: false, phase: 'running' }), { stays: true })
  }],
  // Its own keys, and its list
  ['pause-resume', 'sending&long=1&devices=2', async (t) => {
    await t.change('Pause', () => key(t.page, 'Pause').click(), { stays: true })
    await t.change('Resume', () => key(t.page, 'Resume').click(), { stays: true })
    await t.change('paused there', () => t.mock('set', { phase: 'paused', shown: 'paused_there' }), { stays: true, mayMove: ['keys'] })
  }],
  ['cancel-question', 'sending&long=1&devices=2', async (t) => {
    await t.change('Cancel asks first', () => key(t.page, 'Cancel').click(), { stays: true, mayMove: ['keys'] })
    await t.change('Keep sending', () => key(t.page, 'Keep sending').click(), { stays: true, mayMove: ['keys'] })
  }],
  // (In a short window the list is a page over the card)
  ['list-opens', 'sending&long=1&devices=2&items=427', async (t) => {
    await t.change('Show all', () => key(t.page, 'Show all').click(), { stays: true, mayMove: ['meter'] })
    await t.change('Hide', () => key(t.page, 'Hide').click(), { stays: true, mayMove: ['meter'] })
  }],
  // A second computer: the screen changes once, straight to the list of transfers, and once back
  ['second-joins', 'sending&long=1&devices=2', async (t) => {
    await t.change('a second computer’s transfer starts', () => t.mock('join'))
    await t.change('the first one ends', () => t.mock('finish'))
  }],
  ['second-joins-added', 'sending&long=1&devices=2', async (t) => {
    await t.mock('accepts')
    await t.change('three more, for both computers', () => addFiles(t).then(() => t.page.waitForSelector('[data-stage-view="sessions"]', { timeout: 3000 })))
  }],

  // The Shelf (§6): its box grows line by line, and the lock and Add only go down with its edge
  ['shelf-box', 'online&devices=2&shelf=1', async (t) => {
    await key(t.page, 'Shelf').click()
    const text = t.page.getByRole('textbox', { name: 'Text to keep' })
    await text.click()
    await t.page.keyboard.type('Bring the thick coats')
    await t.still()
    /** …and so many lines show (a box that never grew wouldn't move anything either) */
    const shows = (lines) => t.page.waitForFunction((least) => document.querySelector('textarea[aria-label="Text to keep"]').clientHeight >= least, lines * 21, { timeout: 3000 })
    const line = (words) => t.page.keyboard.press('Enter').then(() => t.page.keyboard.type(words))
    await t.change('a second line', () => line('and the old map').then(() => shows(2)), { stays: true, mayMove: ['writing'] })
    await t.change('a third', () => line('not the new one').then(() => shows(3)), { stays: true })
    await t.change('a page of it is pasted', () => text.fill('Harbour walk\n\n'.repeat(20)).then(() => shows(4)), { stays: true })
    await t.change('one line again', () => text.fill('Bring the thick coats'), { stays: true, mayMove: ['writing'] })
    await t.change('Add', () => key(t.page, 'Add').click(), { stays: true })
  }],
  // …the same text as a page over the card, and back; and an item on it, changed, and made small with that
  ['shelf-page', 'online&devices=2&shelf=1', async (t) => {
    await key(t.page, 'Shelf').click()
    await t.page.getByRole('textbox', { name: 'Text to keep' }).fill('Harbour walk\n\nTake the thick coats')
    await t.still()
    const page = t.page.getByRole('dialog', { name: 'New note' })
    await t.change('the arrows', () => key(t.page, 'Open as a page').click().then(() => page.waitFor()), { stays: true })
    // (as dots a text has no lines in WebKit: the box under the page is one line high again)
    await t.change('the lock', () => page.getByRole('button', { name: 'Private' }).click(), { stays: true, mayMove: ['writing'] })
    await t.change('Reveal', () => page.getByRole('button', { name: 'Reveal' }).click(), { stays: true })
    await t.change('Esc', () => t.page.keyboard.press('Escape').then(() => page.waitFor({ state: 'detached' })), { stays: true })
  }],
  ['shelf-item', 'online&devices=2&shelf=long', async (t) => {
    await key(t.page, 'Shelf').click()
    await t.still()
    const page = t.page.getByRole('dialog', { name: 'Edit note' })
    await t.change('a press on it', () => key(t.page, 'Open this item').click().then(() => page.waitFor()), { stays: true })
    await t.change('something is typed', () => t.page.keyboard.type(' and the tide table'), { stays: true })
    await t.change('another computer writes a new text into it', () =>
      t.page
        .evaluate(async () => {
          const { invoke } = window.__TAURI_INTERNALS__
          const { shelf } = await invoke('portal_snapshot')
          await invoke('portal_shelf_edit', { id: shelf[0].id, name: null, text: 'Harbour walk, Monday', private: null, seen: null })
        })
        .then(() => page.getByText('This was changed on another computer.').waitFor()), { stays: true })
    await t.change('Esc', () => t.page.keyboard.press('Escape').then(() => page.waitFor({ state: 'detached' })), { stays: true })
    await t.change('opened again', () => key(t.page, 'Open this item').click().then(() => page.waitFor()), { stays: true })
    await t.change('Undo changes', () => key(t.page, 'Undo changes').click(), { stays: true })
    await t.change('the arrows in', () => key(t.page, 'Make it small').click().then(() => page.waitFor({ state: 'detached' })), { stays: true })
    await t.change('a private one', () => key(t.page, 'Open this private item').click().then(() => page.waitFor()), { stays: true })
    await t.change('Reveal', () => key(t.page, 'Reveal').click().then(() => page.getByRole('textbox').waitFor()), { stays: true })
    await t.change('the arrows in again', () => key(t.page, 'Make it small').click().then(() => page.waitFor({ state: 'detached' })), { stays: true })
  }],

  // Menus, popovers and sheets come in their place and go, and nothing else moves
  ['menus-clipboard', 'online&devices=2&clip=history', async (t) => {
    await key(t.page, 'Clipboard').click()
    await t.still()
    await openClose(t, menu('More clipboard options'), () => key(t.page, 'More clipboard options').click())
    await openClose(t, popover('share-clipboard'), () => key(t.page, 'Change').click())
    // …and the same card from the switch's words, which the smallest window has no room for
    const words = t.page.locator('button[aria-haspopup="dialog"]').first()
    if (await words.isVisible()) await openClose(t, popover('share-clipboard'), () => words.click())
  }],
  ['menus-rows', 'online&devices=2&shelf=1', async (t) => {
    await rowMenu(t, 'section[aria-label="Recent"] li')
    await key(t.page, 'History').click()
    await t.still()
    await rowMenu(t, 'ul[aria-label="History"] li')
    await key(t.page, 'Shelf').click()
    await t.still()
    await rowMenu(t, '[data-stage-view="shelf"] li')
  }],
  ['menu-add', 'online&devices=2&pick=mixed', async (t) => {
    await key(t.page, 'Add files').click()
    await t.page.waitForSelector('button[aria-label="Add more"]', { timeout: 8000 })
    await t.page.waitForTimeout(1800)
    await openClose(t, menu('Add more'), () => key(t.page, 'Add more').click())
  }],
  ['settings-menu-sheet', 'online&devices=2', async (t) => {
    await key(t.page, 'Settings').click()
    await t.still()
    await openClose(t, sheet, () => key(t.page, 'Change').click())
    await t.change('Devices', () => t.page.getByRole('tab', { name: 'Devices' }).click())
    const more = t.page.locator('button[aria-haspopup="menu"]').first()
    await openClose(t, menu(await more.getAttribute('aria-label')), () => more.click())
    await t.change('Received files', () => t.page.getByRole('tab', { name: 'Received files' }).click())
  }],
  ['speed', 'sending&long=1&devices=2', (t) => openClose(t, popover('speed'), () => t.page.locator('[data-stage-view] button[aria-haspopup="dialog"]').click())],
  // Report a problem (§11.2): over the send, which stays as it is under it. No trip to Help
  ['report', 'sending&long=1&devices=2', async (t) => {
    const open = async (say) => {
      await t.change('“speed” opens', () => key(t.page, 'About this speed').click(), { expects: popover('speed'), stays: true })
      await t.change(say, () => key(t.page, 'Seems far too slow? Report it').click(), { expects: report, gone: popover('speed'), stays: true })
    }
    await open('“report” opens')
    await t.change('“report” closes', () => t.page.keyboard.press('Escape'), { gone: report, stays: true })
    await open('…and again')
    await t.change('Save report', () => key(t.page, 'Save report').click(), { expects: report, stays: true })
    await t.change('Done', () => key(t.page, 'Done').click(), { gone: report, stays: true })
  }],
  // Its keyboard: ready to write after what's there, round and round in the sheet, back where it was.
  // A click beside it takes nothing away that somebody wrote
  ['report-keyboard', 'sending&long=1&devices=2', async (t) => {
    await key(t.page, 'About this speed').click()
    await key(t.page, 'Seems far too slow? Report it').click()
    await t.still()
    same('it opens on', await focused(t), 'What happened?')
    const box = t.page.getByRole('textbox', { name: 'What happened?' })
    const known = await box.inputValue()
    if (!/^Sending to .+ was slow: \d+(\.\d)? MB\/s over Wi-Fi\.$/.test(known)) throw new Error(`it opens with “${known}”`)
    await t.page.keyboard.type(' Since today.')
    same('typed at the end of it', await box.inputValue(), `${known} Since today.`)
    const round = []
    for (let i = 0; i < 5; i++) {
      await t.page.keyboard.press('Tab')
      round.push(await focused(t))
    }
    same('Tab goes to', round, ['Add the technical logNames, addresses and file names are hidden.', 'Cancel', 'Save report', 'Close', 'What happened?'])
    await t.page.keyboard.press('Shift+Tab')
    same('Shift and Tab goes to', await focused(t), 'Close')
    await t.change('a click beside it', () => t.page.mouse.click(8, 200), { expects: report, stays: true })
    same('what was typed is still there', await box.inputValue(), `${known} Since today.`)
    // Nothing behind it can be reached, by a screen reader either; on Windows the window's own three keys can
    const reach = () => t.page.evaluate(() => {
      const free = (el) => !!el && !el.closest('[inert]')
      const own = [...document.querySelectorAll('header [data-close]')].map((x) => x.parentElement)[0]
      const box = own?.getBoundingClientRect()
      return {
        screen: free(document.querySelector('[data-stage-card]')),
        gear: free(document.querySelector('button[aria-label="Settings"]')),
        window: !own || (free(own) && own.contains(document.elementFromPoint(box.x + box.width / 2, box.y + box.height / 2))),
      }
    })
    same('within reach while it’s open', await reach(), { screen: false, gear: false, window: true })
    // A key that belongs to the input method isn't for the sheet: the Mac's engine sends the Esc that ends composing like this
    await t.page.evaluate(() => {
      const esc = new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true })
      Object.defineProperty(esc, 'keyCode', { value: 229 })
      document.activeElement.dispatchEvent(esc)
    })
    await t.still()
    same('after the input method’s Esc', await box.inputValue(), `${known} Since today.`)
    await t.change('Esc closes it, and only it', () => t.page.keyboard.press('Escape'), { gone: report, stays: true })
    same('and the keyboard is back at', await focused(t), 'About this speed')
    same('within reach afterwards', await reach(), { screen: true, gear: true, window: true })
    // What was typed is there again, also from another place, until a report is saved
    await key(t.page, 'Details').click()
    await t.still()
    await key(t.page, 'Report a problem').click()
    await t.still()
    same('opened again', await box.inputValue(), `${known} Since today.`)
    await key(t.page, 'Save report').click()
    await t.still()
    await key(t.page, 'Done').click()
    await t.still()
    same('and the keyboard is back at', await focused(t), 'Report a problem')
    await key(t.page, 'Report a problem').click()
    await t.still()
    same('after it was saved', await box.inputValue(), '')
  }],
  // A picture of the problem, dropped on it: that's not for the other computer
  ['report-drop', 'sending&long=1&devices=2', async (t) => {
    await key(t.page, 'About this speed').click()
    await key(t.page, 'Seems far too slow? Report it').click()
    await t.still()
    await t.change('a drop on the report', () => addFiles(t), { expects: report, stays: true })
    await t.page.waitForTimeout(700)
    await t.change('Esc', () => t.page.keyboard.press('Escape'), { gone: report, stays: true })
    same('files that joined the send', await t.page.getByText('3 more items', { exact: true }).count(), 0)
    await t.change('the same drop without it', () => addFiles(t).then(() => added(t)), { stays: true })
  }],
  // A long log takes a moment: the key says so. Closed meanwhile, a note says where it is
  ['report-slow', 'sending&long=1&devices=2&report=slow', async (t) => {
    await key(t.page, 'About this speed').click()
    await key(t.page, 'Seems far too slow? Report it').click()
    await t.still()
    await t.change('Save report', () => key(t.page, 'Save report').click(), { expects: report, stays: true })
    same('the key says', await focused(t), 'Saving…')
    await t.change('Esc', () => t.page.keyboard.press('Escape'), { gone: report, stays: true })
    await t.mock('reportEnds')
    await t.page.getByText(/^“Ithmo report .+\.txt” is in Downloads$/).first().waitFor({ timeout: 4000 })
  }],
  // …or a note why it isn't there. Its key goes back to what was typed
  ['report-slow-fails', 'failed&devices=2&report=slow-fails', async (t) => {
    const box = t.page.getByLabel('What happened?')
    await key(t.page, 'Report a problem').click()
    await t.still()
    await box.press('End')
    await box.pressSequentially(' Twice.')
    const typed = await box.inputValue()
    await key(t.page, 'Save report').click()
    await t.change('Esc', () => t.page.keyboard.press('Escape'), { gone: report, stays: true })
    await t.mock('reportEnds')
    const note = t.page.locator('[data-note="log"]')
    await note.waitFor({ timeout: 4000 })
    same('the note', await note.locator('[data-note-title], [data-note-line]').allInnerTexts(), ['The report wasn’t saved', 'There’s no room left on this disk.'])
    await note.getByRole('button', { name: 'Report a problem', exact: true }).click()
    await t.still()
    same('what was typed', await box.inputValue(), typed)
    same('notes that are still there', await note.count(), 0)
  }],
  // A note that's there steps aside for it, as for every sheet, and comes back: nothing runs out unseen
  ['report-note', 'sending&devices=2', async (t) => {
    await t.mock('copyPrivate')
    await noteComes(t, 'clipboard')
    await key(t.page, 'About this speed').click()
    await t.still()
    await t.change('the report', () => key(t.page, 'Seems far too slow? Report it').click(), { expects: report, gone: note('clipboard'), stays: true })
    await t.change('Esc', () => t.page.keyboard.press('Escape').then(() => noteComes(t, 'clipboard')), { expects: note('clipboard'), gone: report, stays: true })
  }],
  // The other ways in: the screen under it is still the one it was
  ['report-elsewhere', 'failed&devices=2', async (t) => {
    await openClose(t, report, () => key(t.page, 'Report a problem').click())
    await t.change('Details', () => key(t.page, 'Details').click())
    await openClose(t, report, () => key(t.page, 'Report a problem').click())
    await t.change('Settings', () => key(t.page, 'Settings').click())
    await t.change('About', () => key(t.page, 'About').click())
    await openClose(t, report, () => key(t.page, 'Report a problem').click())
    await t.change('Back', () => key(t.page, 'Back').click())
    await t.change('Help', () => key(t.page, 'Help').click())
    await key(t.page, 'How do I report it?').click()
    await t.still()
    await openClose(t, report, () => key(t.page, 'Report a problem').click())
  }],
  ['welcome-sheet', 'first-run', (t) => openClose(t, sheet, () => key(t.page, 'Change').click()), { ready: 'text=Get started' }],
]

// (Ithmo's pop-up over the desktop is a page of its own, and so is its film: popup.mjs)
const ALL = CASES

/* ---- The recorder ------------------------------------------------------------ */

/** Runs inside the page, every frame */
const RECORDER = (groups) => {
  /** What has a name of its own: where the name is */
  const NAMED = { screen: 'data-stage-view', note: 'data-note', notice: 'data-notice', message: 'data-message', menu: 'data-menu', popover: 'data-popover', sheet: 'data-sheet' }
  const named = Object.values(NAMED).map((a) => `[${a}]`)
  /** What stands in the window. Not what's in a list: rows come, go and close up (the list itself
      is followed); not what's in a line of text, or in something that has its own name: it moves with it */
  const inside = ['li *', 'p *', ...named.filter((n) => n !== '[data-stage-view]').map((n) => `${n} *`)].join(', ')
  const PARTS = ['h1', 'h2', 'h3', 'p', 'button', 'input', 'textarea', 'canvas', 'ul', 'ol', 'section', 'header', '[data-meter]', '[role="progressbar"]', '[role="group"]', '[data-main-keys]']
    .map((s) => `${s}:not(${inside})`)
    .join(', ')
  /** What moved is said by its kind, so that one known failure doesn't cover another */
  const KINDS = { tile: '[role="checkbox"]', orb: '[data-meter] canvas' }
  const kindOf = (el) => Object.keys(KINDS).find((k) => el.matches(KINDS[k])) ?? 'part'
  /** These are as wide as their words: with other words it's another thing ("6 items", "5 items") */
  const TEXT = 'h1, h2, h3, p'
  const BY_WORDS = `${TEXT}, button:not([role])`
  const times = []
  const things = []
  const steps = []
  const layout = []
  const known = new Map()
  const t0 = performance.now()
  let changed = { ms: t0, frame: 0 }
  let began = t0
  let stop = false

  const wordsOf = (el) => (el.getAttribute('aria-label') ?? el.textContent ?? '').trim().replace(/\s+/g, ' ')
  const describe = (el, kind) => {
    const what = kind !== 'part' ? kind : el.matches('button') ? 'key' : (el.getAttribute('role') ?? el.tagName.toLowerCase())
    const text = wordsOf(el)
    return `the ${what}${text ? ` “${text.length > 40 ? `${text.slice(0, 38)}…` : text}”` : ''}`
  }
  /** Where it is. Text: where its words are, not the box around them, which nobody sees, nor the
      spinner in front of them */
  const range = document.createRange()
  const rect = (el, text) => {
    if (!text) return el.getBoundingClientRect()
    const walk = document.createTreeWalker(el, NodeFilter.SHOW_TEXT)
    let [left, top, right, bottom] = [Infinity, Infinity, -Infinity, -Infinity]
    for (let n = walk.nextNode(); n; n = walk.nextNode()) {
      if (!n.data.trim()) continue
      range.selectNodeContents(n)
      const r = range.getBoundingClientRect()
      if (!r.width) continue
      left = Math.min(left, r.left)
      top = Math.min(top, r.top)
      right = Math.max(right, r.right)
      bottom = Math.max(bottom, r.bottom)
    }
    return right > left ? { x: left, y: top, width: right - left, height: bottom - top } : { x: 0, y: 0, width: 0, height: 0 }
  }
  const meet = (el, kind, name) => {
    const thing = {
      id: things.length,
      kind,
      name,
      say: kind in NAMED ? `the ${kind} “${name}”` : describe(el, kind),
      groups: Object.keys(groups).filter((g) => el.matches(groups[g])),
      track: [],
    }
    things.push(thing)
    known.set(el, thing)
    return thing
  }
  const follow = (frame, now) => {
    const moves = () => {
      changed = { ms: now, frame }
    }
    const opacity = new Map()
    // its own times that of everything it's in
    const seen = (el) => {
      if (!el) return 1
      let o = opacity.get(el)
      if (o === undefined) {
        const cs = getComputedStyle(el)
        o = cs.visibility === 'hidden' || cs.display === 'none' ? 0 : Number(cs.opacity) * seen(el.parentElement)
        opacity.set(el, o)
      }
      return o
    }
    const write = (thing, x, y, w, h, o) => {
      const last = thing.track.at(-1)
      if (last && [x, y, w, h, o].every((v, i) => Math.abs(v - last[i + 1]) < 0.01)) return
      if (last && (Math.abs(o - last[5]) > 0.01 || Math.max(...[x, y, w, h].map((v, i) => Math.abs(v - last[i + 1]))) > 0.5)) moves()
      thing.track.push([frame, x, y, w, h, o])
    }
    const here = new Set()
    const look = (el, kind, name) => {
      let thing = known.get(el)
      if (!thing) moves()
      if (!thing || thing.name !== name) {
        // (other words, other thing: a number that counts isn't a movement, and doesn't keep a step waiting)
        thing?.track.push([frame, 0, 0, 0, 0, 0])
        thing = meet(el, kind, name)
      }
      const r = rect(el, !(kind in NAMED) && el.matches(TEXT))
      here.add(el)
      // (words for a screen reader only are a pixel wide)
      write(thing, r.x, r.y, r.width, r.height, r.width > 1 && r.height > 1 ? seen(el) : 0)
    }
    for (const kind in NAMED) for (const el of document.querySelectorAll(`[${NAMED[kind]}]`)) look(el, kind, el.getAttribute(NAMED[kind]))
    for (const el of document.querySelectorAll(PARTS)) if (!here.has(el)) look(el, kindOf(el), el.matches(BY_WORDS) ? wordsOf(el) : '')
    for (const [el, thing] of known) {
      if (here.has(el)) continue
      write(thing, 0, 0, 0, 0, 0)
      known.delete(el)
    }
  }

  // The card and the screens in it (Mission 10 §1.1)
  const met = new WeakSet()
  let epoch = null // { card, box, above } from the frame a new screen first existed, or a notice came or went above it
  const fits = (now) => {
    const card = document.querySelector('[data-stage-card]')
    if (!card) return
    const c = { w: card.clientWidth, h: card.clientHeight }
    const layers = [...card.querySelectorAll(':scope > [data-stage-view]')]
    const views = layers.map((v) => ({ w: v.offsetWidth, h: v.offsetHeight, pos: getComputedStyle(v).position }))
    // Before the stylesheet applies (dev server only: Vite injects CSS from
    // script) or before the card has a size, there is nothing to judge.
    if (!layers.length || c.h <= 100 || !views.every((v) => v.pos === 'absolute' || v.pos === 'static')) return
    const above = document.querySelectorAll('[data-notice]').length
    const fresh = layers.some((v) => !met.has(v)) || epoch?.above !== above
    layers.forEach((v) => met.add(v))
    const wrong = (why) => layout.push(`${steps.at(-1)?.say ?? 'at first'}, after ${Math.round(now - began)} ms: ${why}`)
    if (fresh || !epoch || epoch.card !== card) epoch = { card, box: c, above }
    else if (Math.abs(epoch.box.w - c.w) > 0.5 || Math.abs(epoch.box.h - c.h) > 0.5)
      wrong(`the card changed size after the new screen's first frame: ${epoch.box.w}×${epoch.box.h} → ${c.w}×${c.h}`)
    for (const v of views)
      if (Math.abs(v.w - c.w) > 1 || Math.abs(v.h - c.h) > 1)
        wrong(`a screen is ${v.w}×${v.h} in a card of ${c.w}×${c.h} (${views.length} screens, ${views.map((x) => x.pos).join('/')})`)
  }

  const tick = () => {
    if (stop) return
    const now = performance.now()
    times.push(now - t0)
    follow(times.length - 1, now)
    fits(now)
    requestAnimationFrame(tick)
  }
  requestAnimationFrame(tick)

  const now = () => ({ ms: performance.now(), frame: times.length })
  window.__film = {
    begin(step) {
      began = performance.now()
      steps.push({ ...step, from: Math.max(times.length - 1, 0), to: 0 })
    },
    /** Done what the step does: what comes of it is still to come */
    acted() {
      changed = now()
    },
    /** Nothing has moved, come or gone for a quarter of a second (on a busy computer: for some frames) */
    still: () => now().ms - changed.ms > 250 && now().frame - changed.frame > 8,
    end() {
      steps.at(-1).to = times.length - 1
    },
    done() {
      stop = true
      return { times, things, steps, layout }
    },
  }
}
const RECORD = `(${RECORDER.toString()})(${JSON.stringify(MAY_MOVE)})`

/* ---- The run ------------------------------------------------------------------ */

const launcher = engine === 'webkit' ? webkit : chromium
const channel = engine === 'msedge' || engine === 'chrome' ? engine : undefined
const browser = await launcher.launch({ channel })
console.log(`engine: ${engine} ${browser.version()}`)

// What fails today and is on the list (scripts/known-failures.mjs) is said and not counted
const names = ALL.map(([name]) => name)
const book = ledger('frames', { cases: names, verbose: !!process.env.FRAMES_VERBOSE })
const mine = partOf(names, arg('part', '')).filter((name) => !only || only.split(',').includes(name))

async function run([name, state, steps, { tips = false, ready = '[data-stage-card]' } = {}], { os, size: [w, h], theme, csp }) {
  const where = { engine: engine === 'webkit' ? 'webkit' : 'chromium', os, size: `${w}×${h}`, theme, csp: csp ? 'nonce CSP' : '' }
  const launch = name === 'launch'
  const page = await browser.newPage({ viewport: { width: w, height: h }, colorScheme: theme })
  const problems = []
  let sure = true
  try {
    if (!tips) await page.addInitScript(() => localStorage.setItem('ithmo.tips.seen', '["send","clipboard","shelf"]'))
    // the first paint: record from the moment the page starts
    if (launch) await page.addInitScript(RECORD)
    await page.goto(`${base}?mock=${state}&os=${os}`)
    // (the recorder counts from the moment the card is there: at launch a slow computer can mount it
    // well after the page has loaded; "only 1 frames recorded" on Windows CI, 2026-12-20)
    if (!(await page.waitForSelector(ready, { timeout: 30_000 }).then(() => true, () => false))) {
      // (one page in some thousands on GitHub's Windows, as in overlap.mjs: how far it got is said, and it's
      // loaded once more. A second time is a real failure)
      const far = await page.evaluate(() => {
        const got = performance.getEntriesByType('resource')
        return `${document.readyState}, ${got.length} files, the last ${got.at(-1)?.name.split('/').slice(-2).join('/')} after ${Math.round(got.at(-1)?.responseEnd ?? 0)} of ${Math.round(performance.now())} ms; root ${document.getElementById('root')?.childElementCount}`
      }).catch((e) => String(e.message).split('\n')[0])
      console.log(`(${name}, ${where.size}: ${state} wasn’t ready after 30 s: ${far})`)
      await page.reload()
      await page.waitForSelector(ready, { timeout: 60_000 })
    }
    if (!launch) {
      await page.waitForTimeout(900) // starting isn't what's measured here
      // What Tauri does to the CSP when index.html has an inline <style>. Not at launch: the dev server
      // adds its CSS from script, which that CSP blocks (the build links its stylesheet)
      if (csp)
        await page.evaluate(() => {
          const m = document.createElement('meta')
          m.httpEquiv = 'Content-Security-Policy'
          m.content = "style-src 'self' 'unsafe-inline' 'nonce-tauri-build-time'"
          document.head.appendChild(m)
        })
      await page.evaluate(RECORD)
      await page.waitForTimeout(50)
    } else await page.waitForTimeout(1200)
    const still = async () => {
      await page.evaluate(() => window.__film.acted())
      await page.waitForFunction(() => window.__film.still(), null, { timeout: 8000 })
    }
    await steps({
      page,
      still,
      mock: (what, ...args) => page.evaluate(([what, args]) => window.__mock[what](...args), [what, args]),
      /** One step: from the last frame before it to the next still one (`quick`: only this long) */
      async change(say, act, { quick, ...step } = {}) {
        await page.evaluate((step) => window.__film.begin(step), { say, ...step })
        await act()
        if (quick) await page.waitForTimeout(quick)
        else await still()
        await page.evaluate(() => window.__film.end())
      },
    })
    const film = await page.evaluate(() => window.__film.done())
    if (film.times.length < 5) problems.push({ what: 'recorded', text: `only ${film.times.length} frames` })
    if (film.layout.length) problems.push({ what: 'layout', text: `${film.layout.length} bad frames of ${film.times.length}; first: ${film.layout[0]}` })
    for (const step of film.steps) problems.push(...judge(film, step))
    // A film with gaps shows what's wrong in it, not that nothing is: what a gap this long can hide
    // is a note leaving, or a screen (0.12 s)
    sure = longestGap(film) < 100
  } catch (e) {
    problems.push({ what: 'error', text: String(e).split('\n')[0] })
  } finally {
    await page.close()
  }
  book.run(name, where, problems, { sure })
}

const queue = ALL.filter(([name]) => mine.includes(name)).flatMap((c) => RUNS.filter((r) => oses.includes(r.os)).map((r) => [c, r]))
await Promise.all(
  Array.from({ length: jobs }, async () => {
    for (let next = queue.shift(); next; next = queue.shift()) await run(...next)
  }),
)
await browser.close()
process.exit(book.done() ? 1 : 0)
