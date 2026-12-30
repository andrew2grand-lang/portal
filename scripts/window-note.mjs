// What failed or needs a decision, and good news, said in a note over the card (Mission 11 §7.2), pressed
// in the browser preview:
//   - Send clipboard on a private copy: the words, Put on Shelf, Send anyway, and that each means
//     this copy and no other;
//   - a refusal is said in the note itself, and a key that can't work any more goes;
//   - with keys on it, it stays: for a minute, through a click beside it and an Esc that isn't for it;
//     without any it goes after 8 seconds;
//   - it takes no focus; it's in the Tab order before the foot; Esc closes it when the focus is in it;
//   - one at a time: what came of a press shows at once, what was there waits behind it and is counted;
//   - every message of the core has its words and its keys, and each key asks the core for that;
//   - what the window couldn't do is said with a key that does it: a setting, a send, a file;
//   - good news stands in the same place, never in the foot's row (Mission 12, item 33), and goes by itself:
//     nothing for a copy made here, no tick on "Not synced"; what came by itself waits, but not for long;
//   - Settings → General has the two switches, and each saves what it says.
// Where it may stand is overlap.mjs's (NOTES), how it comes and goes frames.mjs's.
//
// Usage: node scripts/with-dev-server.mjs scripts/window-note.mjs [--engine=chrome|webkit|msedge] [--only=words of a case]
import { chromium, webkit } from 'playwright'

const arg = (name, fallback) => process.argv.find((a) => a.startsWith(`--${name}=`))?.slice(name.length + 3) ?? fallback
const base = process.env.PORTAL_URL ?? 'http://localhost:5180/'
const engine = arg('engine', 'chromium')
const only = arg('only', '')
const launcher = engine === 'webkit' ? webkit : chromium
const channel = engine === 'msedge' || engine === 'chrome' ? engine : undefined
const browser = await launcher.launch({ channel })
console.log(`engine: ${engine} ${browser.version()}`)

const PRIVATE = 'Not sent: it’s marked private'
const SINCE = 'Something else has been copied since.'

/* ---- What the page is asked, and what it shows ------------------------------------------ */

const key = (p, name) => p.getByRole('button', { name, exact: true }).first()
const press = (p, name) => key(p, name).click()
const NOTE = '[data-note-kind="note"]'
/** The note showing: its title, its line and its keys (without the ×); null: none */
const note = (p) =>
  p.evaluate((sel) => {
    const el = document.querySelector(sel)
    if (!el) return null
    const text = (x) => el.querySelector(`[data-note-${x}]`)?.textContent.trim() ?? ''
    const keys = [...el.querySelectorAll('[data-note-keys] button')].map((b) => b.textContent.trim())
    return { title: text('title'), line: text('line'), keys, more: text('more'), alert: !!el.querySelector('[role="alert"]'), good: !!el.querySelector('[data-icon="ok"]') }
  }, NOTE)
/** Until the note is this one (or `null`: until there's none) */
const until = async (p, want, ms = 3000) => {
  let now = null
  for (const t0 = Date.now(); Date.now() - t0 < ms; ) {
    now = await note(p)
    if (want === null ? !now : now && Object.entries(want).every(([k, v]) => JSON.stringify(now[k]) === JSON.stringify(v))) return now
    await p.waitForTimeout(40)
  }
  throw new Error(`the note should be ${want ? JSON.stringify(want) : 'gone'}, and is ${JSON.stringify(now)}`)
}
/** What's in the window's foot: Details, History and the arrow, and never a message (Mission 12, item 33) */
const foot = (p) => p.evaluate(() => [...document.querySelectorAll('[data-foot]')].at(-1)?.innerText.replace(/\s+/g, ' ').trim() ?? '')
const FOOT = 'Details History'
/** Good news: a note with a tick, no key and nothing in the foot */
const good = async (p, title, line) => {
  const words = (is, want) => (want instanceof RegExp ? want.test(is) : want === undefined || is === want)
  let now = null
  for (const t0 = Date.now(); Date.now() - t0 < 3000; await p.waitForTimeout(40)) {
    now = await note(p)
    if (now && words(now.title, title) && words(now.line, line)) {
      ok(!now.keys.length && !now.alert && now.good, `good news is a note with a tick, and no keys: ${JSON.stringify(now)}`)
      equal(await foot(p), FOOT, 'in the foot')
      return
    }
  }
  throw new Error(`the note should say ${title}, and is ${JSON.stringify(now)}`)
}
/** The note with this title is gone, and nothing or good news stands there */
const dealtWith = async (p, title) => {
  let now = null
  for (const t0 = Date.now(); Date.now() - t0 < 3000; await p.waitForTimeout(40)) {
    now = await note(p)
    if (!now || (now.good && now.title !== title)) return
  }
  throw new Error(`the note should be dealt with, and is ${JSON.stringify(now)}`)
}
/** What the core was asked for since the last look: [{ cmd, args }] */
const asked = (p, cmd) => p.evaluate((cmd) => window.__mock.calls.splice(0).filter((c) => c.cmd === cmd).map((c) => c.args), cmd)
/** Runs in the page before anything else: its long timers and Date.now() can be moved on. (Not Playwright's clock:
    that moves performance.now() too, and the browser's own animations then wait for the time that was jumped) */
const CLOCK = () => {
  const [now, set, clear] = [Date.now.bind(Date), window.setTimeout.bind(window), window.clearTimeout.bind(window)]
  const long = new Map()
  let ahead = 0
  Date.now = () => now() + ahead
  window.setTimeout = (f, ms = 0, ...args) => {
    if (ms < 1000) return set(f, ms, ...args)
    const id = set(() => long.delete(id) && f(...args), ms)
    long.set(id, { due: Date.now() + ms, f: () => f(...args) })
    return id
  }
  window.clearTimeout = (id) => {
    long.delete(id)
    clear(id)
  }
  window.__jump = (ms) => {
    ahead += ms
    for (const [id, t] of [...long]) {
      if (t.due > Date.now() || !long.has(id)) continue
      window.clearTimeout(id)
      t.f()
    }
  }
}
/** So much later (ms). First a moment for what's there now to start its clock */
const jump = async (p, ms) => {
  await p.waitForTimeout(150)
  await p.evaluate((ms) => window.__jump(ms), ms)
  await p.waitForTimeout(250)
}
const mock = (p, what, ...args) => p.evaluate(([what, args]) => window.__mock[what](...args), [what, args])
const equal = (is, want, what) => {
  if (JSON.stringify(is) !== JSON.stringify(want)) throw new Error(`${what}: ${JSON.stringify(is)}, not ${JSON.stringify(want)}`)
}
const ok = (is, what) => {
  if (!is) throw new Error(what)
}
/** Clipboard, and Send clipboard is pressed */
const sendClipboard = async (p) => {
  await press(p, 'Clipboard')
  await press(p, 'Send clipboard')
}

/** Nobody has seen a tip here yet */
const NO_TIPS_SEEN = '[]'
/** The title of the tip that shows; null: none */
const tip = (p) => p.evaluate(() => document.querySelector('[data-note-kind="tip"] [data-note-title]')?.textContent.trim() ?? null)
/** Opens this page (if it isn't already), and its tip comes and is put away; or there's none in a good while */
const tipOn = async (p, place, comes) => {
  await press(p, place)
  if (comes) {
    await p.waitForSelector('[data-note-kind="tip"]', { timeout: 3000 }).catch(() => {
      throw new Error(`${place} has no tip`)
    })
    // (seen, once it has been there a second)
    await p.waitForFunction((id) => localStorage.getItem('ithmo.tips.seen')?.includes(id), place.toLowerCase(), { timeout: 4000 })
    if (place !== 'Shelf') await p.locator('[data-note-kind="tip"]').getByRole('button', { name: 'Dismiss' }).click()
    return
  }
  await p.waitForTimeout(1800)
  equal(await tip(p), null, `the tip on ${place}`)
}
/** Settings → Advanced → Show the welcome again, and one of its two keys */
const welcomeAgain = async (p, name) => {
  await press(p, 'Settings')
  await press(p, 'Advanced')
  await press(p, 'Show the welcome again')
  await press(p, name)
  await key(p, 'Settings').waitFor()
}
/** Help's first page, nothing opened there and nothing searched for */
const tipsAgain = async (p) => {
  await press(p, 'Settings')
  await press(p, 'Help')
  await press(p, 'Show tips again')
  await p.getByText('They’ll show again.').waitFor()
}

/* ---- The cases: [name, the preview's query, what's done and seen, size, the tips seen before: all] --- */

const CASES = [
  ['a private copy: what it says', 'online&clip=private', async (p) => {
    await sendClipboard(p)
    const n = await until(p, { title: PRIVATE })
    equal(n.line, '“Tor Browser” asks other apps not to share what you copy there. Password managers do the same.', 'its line')
    equal(n.keys, ['Put on Shelf', 'Send anyway'], 'its keys')
    ok(n.alert, 'a screen reader isn’t told at once (role="alert")')
    equal(await foot(p), FOOT, 'in the foot')
    ok(!(await p.evaluate((sel) => document.querySelector(sel).contains(document.activeElement), NOTE)), 'it took the focus')
  }],
  ['a private copy from an app nobody can name', 'online&clip=private&app=none', async (p) => {
    await sendClipboard(p)
    await until(p, { title: PRIVATE, line: 'The app you copied this from asks other apps not to share what you copy there. Password managers do the same.' })
  }],
  ['a private copy from a password manager isn’t compared with one', 'online&clip=private&app=KeePassXC', async (p) => {
    await sendClipboard(p)
    await until(p, { title: PRIVATE, line: '“KeePassXC” asks other apps not to share what you copy there.' })
  }],
  ['Send anyway sends that copy', 'online&clip=private', async (p) => {
    await sendClipboard(p)
    await until(p, { title: PRIVATE })
    await press(p, 'Send anyway')
    equal(await asked(p, 'portal_send_private'), [{ count: 41 }], 'the core was asked')
    await good(p, /^Sent to Desk PC/)
  }],
  ['Put on Shelf keeps that copy', 'online&clip=private', async (p) => {
    await sendClipboard(p)
    await until(p, { title: PRIVATE })
    await press(p, 'Put on Shelf')
    equal(await asked(p, 'portal_clip_to_shelf'), [{ count: 41 }], 'the core was asked')
    await good(p, 'Kept on the Shelf, private')
  }],
  ['something else was copied since: it says so, its keys go, and then it does', 'online&clip=private', async (p) => {
    await sendClipboard(p)
    await until(p, { title: PRIVATE })
    await mock(p, 'copyAgain')
    await press(p, 'Send anyway')
    await until(p, { title: PRIVATE, line: SINCE, keys: [] })
    // The pointer is still on it: somebody reads
    await jump(p, 20_000)
    ok(await note(p), 'it went from under the pointer')
    await p.mouse.move(10, 10)
    await jump(p, 1500)
    ok(await note(p), 'it went the moment the pointer had left')
    await jump(p, 1000)
    await until(p, null)
  }],
  ['a private picture doesn’t go on the Shelf: that key goes, the other stays', 'online&clip=picture', async (p) => {
    await sendClipboard(p)
    await until(p, { title: PRIVATE })
    await press(p, 'Put on Shelf')
    await until(p, { title: PRIVATE, line: 'Only text goes on the Shelf.', keys: ['Send anyway'] })
  }],
  ['with keys on it, it stays', 'online&clip=private', async (p) => {
    await sendClipboard(p)
    await until(p, { title: PRIVATE })
    await jump(p, 60_000)
    ok(await note(p), 'it went by itself')
    await p.getByRole('heading', { name: 'Copy here, paste there' }).click()
    await p.mouse.click(276, 420)
    await p.keyboard.press('Shift')
    await key(p, 'Send').focus()
    await p.keyboard.press('Escape')
    await p.waitForTimeout(400)
    ok(await note(p), 'a click beside it, or an Esc that wasn’t for it, closed it')
  }],
  ['Esc closes it when the focus is in it, and the focus goes back', 'online&clip=private', async (p) => {
    await press(p, 'Clipboard')
    await key(p, 'Send clipboard').focus()
    await p.keyboard.press('Enter')
    await until(p, { title: PRIVATE })
    await key(p, 'Send anyway').focus()
    await p.keyboard.press('Escape')
    await until(p, null)
    ok(await p.evaluate(() => document.querySelector('[data-stage-view="clipboard"]') !== null), 'the panel behind it closed too')
    equal(await p.evaluate(() => document.activeElement.textContent.trim()), 'Send clipboard', 'the focus is on')
  }],
  ['the × closes it', 'online&clip=private', async (p) => {
    await sendClipboard(p)
    await until(p, { title: PRIVATE })
    await p.locator(NOTE).getByRole('button', { name: 'Dismiss' }).click()
    await until(p, null)
  }],
  ['by Tab: its keys come after the screen’s, before the foot’s', 'online&clip=private', async (p) => {
    await sendClipboard(p)
    await until(p, { title: PRIVATE })
    const order = await p.evaluate(() => [...document.querySelectorAll('button')].filter((b) => b.tabIndex >= 0 && b.offsetParent).map((b) => b.getAttribute('aria-label') ?? b.textContent.trim()))
    const at = (name) => order.indexOf(name)
    ok(at('Send clipboard') < at('Put on Shelf') && at('Send anyway') < at('Dismiss') && at('Dismiss') < at('Details'), `the order is ${order.join(', ')}`)
  }],
  ['a card opens where it stands: it’s away until that closes, and doesn’t blink', 'online&clip=private&devices=3', async (p) => {
    await p.setViewportSize({ width: 420, height: 560 })
    await sendClipboard(p)
    await until(p, { title: PRIVATE })
    await p.evaluate(() => {
      window.__seen = []
      const look = () => {
        const now = document.querySelector('[data-note-kind="note"]') ? 'there' : 'away'
        if (now !== window.__seen.at(-1)) window.__seen.push(now)
        requestAnimationFrame(look)
      }
      look()
    })
    await key(p, 'Change').click()
    await p.waitForTimeout(1200)
    equal((await p.evaluate(() => window.__seen)).join(', '), 'there, away', 'while the card is open')
    await p.keyboard.press('Escape')
    await p.waitForTimeout(600)
    equal((await p.evaluate(() => window.__seen)).join(', '), 'there, away, there', 'when it has closed')
  }],
  ['what came of a press shows at once, and what was there waits, counted', 'online&clip=private&fail=portal_save_settings', async (p) => {
    await sendClipboard(p)
    await until(p, { title: PRIVATE, more: '' })
    await press(p, 'Settings')
    await p.getByRole('switch', { name: 'Show pop-ups' }).click({ force: true })
    await until(p, { title: 'That setting wasn’t saved', more: '1 more' })
    await p.locator(NOTE).getByRole('button', { name: 'Dismiss' }).click()
    await until(p, { title: PRIVATE, more: '' })
  }],
  ['a newer one of its kind takes its place', 'online&clip=private', async (p) => {
    await sendClipboard(p)
    await until(p, { title: PRIVATE })
    await mock(p, 'refuse', 'portal_send_clipboard', 'Another app is using the clipboard right now. Try again in a moment.')
    await press(p, 'Send clipboard')
    await until(p, { title: 'Clipboard not sent', more: '' })
    await mock(p, 'refuse', 'portal_send_clipboard', null)
    await mock(p, 'copyAgain')
    await press(p, 'Try again')
    await good(p, /^Sent to Desk PC/)
  }],
  ['nobody there: it can wait on the Shelf', 'online&clip=history&refuse=portal_send_clipboard:Desk PC isn’t connected right now.', async (p) => {
    await sendClipboard(p)
    await until(p, { title: 'Clipboard not sent', keys: ['Try again', 'Put on Shelf'] })
    await press(p, 'Put on Shelf')
    equal(await asked(p, 'portal_clip_to_shelf'), [{ count: null }], 'the core was asked')
    await good(p, 'Kept on the Shelf')
  }],
  ['nothing on the clipboard: no key helps, and it goes by itself', 'online&clip=history&refuse=portal_send_clipboard:The clipboard is empty. Copy something first.', async (p) => {
    await sendClipboard(p)
    await until(p, { title: 'The clipboard is empty', keys: [] })
    await jump(p, 7000)
    ok(await note(p), 'it was gone after 7 seconds')
    await jump(p, 1500)
    await until(p, null)
  }],
  ['files on the clipboard: one press sends them', 'online&clip=files', async (p) => {
    await sendClipboard(p)
    await until(p, { title: '2 files on the clipboard', keys: ['Send them'] })
    await press(p, 'Send them')
    await until(p, null)
    equal((await asked(p, 'portal_send')).map((a) => a.paths.length), [2], 'so many files were sent')
  }],

  // The core's own messages
  ...['not_shared', 'clipboard_not_sent', 'arrived', 'arrived-many', 'wants_to_send', 'wants_to_pair', 'stopped', 'not_synced', 'not_synced-busy', 'shelf_full', 'pairing_locked'].map((name) => [
    `the core’s ${name}: its words, and each of its keys`,
    'online',
    async (p) => {
      const sample = await p.evaluate(async (name) => (await import('/src/dev/noteSamples.ts')).noteSamples()[name], name)
      const title = [sample.title.name, sample.title.words].filter(Boolean).join(' ')
      for (const [i, k] of sample.keys.entries()) {
        await mock(p, 'note', name)
        await until(p, { title, line: sample.line, keys: sample.keys.map((x) => x.label) })
        await asked(p, '')
        await p.locator(NOTE).getByRole('button', { name: k.label, exact: true }).click()
        await dealtWith(p, title)
        equal(await asked(p, 'portal_note_press'), [{ id: i + 1, does: k.does }], `${k.label} asked for`)
      }
    },
  ]),
  ['the core’s good news', 'online', async (p) => {
    await mock(p, 'note', 'clipboard_sent')
    await good(p, 'Clipboard sent to Desk PC')
  }],
  ['the core says no to a key: said in the note', 'online', async (p) => {
    await mock(p, 'refuse', 'portal_note_press', 'Desk PC isn’t connected right now.')
    await mock(p, 'note', 'not_shared')
    await until(p, { title: 'Not shared' })
    await press(p, 'Send anyway')
    await until(p, { title: 'Not shared', line: 'Desk PC isn’t connected right now.', keys: ['Send anyway'] })
  }],
  ['a question that was answered elsewhere goes', 'offer-in', async (p) => {
    await press(p, 'Settings')
    await mock(p, 'note', 'wants_to_send')
    await until(p, { title: 'Anna’s laptop wants to send' })
    await p.evaluate(() => window.__TAURI_INTERNALS__.invoke('portal_decline', { transferId: '0000000000000001' }).catch(() => {}))
    await p.evaluate(async () => {
      const s = await window.__TAURI_INTERNALS__.invoke('portal_snapshot')
      for (const t of s.transfers) await window.__TAURI_INTERNALS__.invoke('portal_decline', { transferId: t.id })
    })
    await until(p, null)
  }],
  ['what the screen says already isn’t said twice', 'offer-in', async (p) => {
    await mock(p, 'note', 'wants_to_send')
    await p.waitForTimeout(500)
    equal(await note(p), null, 'the offer is on the screen, and the note')
    await press(p, 'Settings')
    await until(p, { title: 'Anna’s laptop wants to send' })
  }],

  // The window's own
  ['a setting that wasn’t saved: Try again tries again', 'online&fail=portal_save_settings', async (p) => {
    await press(p, 'Settings')
    await p.getByRole('switch', { name: 'Show pop-ups' }).click({ force: true })
    const n = await until(p, { title: 'That setting wasn’t saved', keys: ['Try again'] })
    ok(!/invalid args|clearReceiveNote/.test(n.line), `the system’s own words are shown: ${n.line}`)
    await asked(p, '')
    await press(p, 'Try again')
    await until(p, { title: 'That setting wasn’t saved' })
    equal((await asked(p, 'portal_save_settings')).map((a) => a.patch), [{ showPopups: false }], 'the core was asked again')
  }],
  ['a send that was refused: the list stays, and Try again', 'refused', async (p) => {
    await press(p, 'Add files')
    await p.waitForTimeout(1900)
    await p.getByRole('button', { name: /^Send to/ }).click()
    await until(p, { title: 'Not sent to Desk PC', keys: ['Try again'] })
    equal(await p.getByRole('heading', { name: '2 items' }).count(), 1, 'the list is still there')
    await asked(p, '')
    await press(p, 'Try again')
    await until(p, { title: 'Not sent to Desk PC' })
    equal((await asked(p, 'portal_send')).length, 1, 'it was tried again')
  }],
  ['a file that isn’t there any more', 'done-in&got=pdf&moved=1', async (p) => {
    await p.locator('button[aria-label^="Open "]').last().click()
    await until(p, { title: 'That file didn’t open', line: 'It isn’t in Downloads any more. It may have been moved or deleted.', keys: ['Open the folder'] })
  }],
  ['what was added couldn’t be read: it’s off the list, and Try again', 'online&fail=portal_describe', async (p) => {
    await press(p, 'Add files')
    await until(p, { title: 'What you added couldn’t be read', keys: ['Try again'] })
    ok(await key(p, 'Add folder').isVisible(), 'the list is there, counting for ever')
  }],
  ['Windows: folders were marked, and a name was typed: it says so, and Add folder', 'online&pick=folders-left&os=win', async (p) => {
    await press(p, 'Add files')
    await until(p, { title: '2 folders weren’t added', line: 'What you typed was added. Add the folders here.', keys: ['Add folder'] })
    ok(await p.getByRole('heading', { name: /items?$/ }).first().isVisible(), 'what was typed is on the list')
    await asked(p, '')
    await p.locator(NOTE).getByRole('button', { name: 'Add folder' }).click()
    await until(p, null)
    equal((await asked(p, 'plugin:dialog|open')).map((a) => a.options.directory), [true], 'the system’s dialog for folders opens')
  }],

  // Good news
  ['a copy made here says nothing; one from the other computer does', 'online', async (p) => {
    await mock(p, 'copy', 'here')
    await p.waitForTimeout(500)
    equal(await note(p), null, 'for a copy made here, the note')
    await mock(p, 'copy', 'there')
    await good(p, /^From Desk PC, ready to paste/)
  }],
  ['“Not synced” and “Shelf full” are no good news', 'online', async (p) => {
    // (the core's message brings it, as a note; what it told the system's notifications is nothing for the window)
    for (const [name, title, body] of [['not_synced', 'Not synced', 'Too big for the clipboard. Send it as a file.'], ['shelf_full', 'Shelf full', 'Items from Desk PC weren’t kept. Remove some to make room.']]) {
      await mock(p, 'notice', title, body)
      await p.waitForTimeout(300)
      equal(await note(p), null, 'the note')
      await mock(p, 'note', name)
      await until(p, { title })
      equal((await note(p)).good, false, 'a tick on it')
      await p.locator(NOTE).getByRole('button', { name: 'Dismiss' }).click()
      await until(p, null)
    }
  }],
  ['good news goes by itself, and what stood there is back', 'online&clip=private&shelf=1', async (p) => {
    await sendClipboard(p)
    await until(p, { title: PRIVATE })
    await press(p, 'Shelf')
    await press(p, 'Copy')
    await good(p, 'Copied')
    equal((await note(p)).more, '1 more', 'what waits behind it')
    await jump(p, 6500)
    await until(p, { title: PRIVATE, more: '' })
  }],
  ['news that nobody pressed for never takes a question’s place, and isn’t told late', 'online&clip=private', async (p) => {
    await sendClipboard(p)
    await until(p, { title: PRIVATE })
    await mock(p, 'copy', 'there')
    await p.waitForTimeout(400)
    await until(p, { title: PRIVATE, more: '1 more' })
    await jump(p, 6500)
    await until(p, { title: PRIVATE, more: '' })
    await p.locator(NOTE).getByRole('button', { name: 'Dismiss' }).click()
    await until(p, null)
  }],
  ['the longest name there is, in the smallest window', 'online&clip=history&peer=DESKTOP-4F7K2Q_Marketing_Department', async (p) => {
    await sendClipboard(p)
    await good(p, 'Sent to DESKTOP-4F7K2Q_Marketing_Department')
  }, [420, 560]],

  // The app says where to go: its pop-up was pressed (`open_at` in src-tauri/src/window.rs)
  ['“portal:open” goes there, and what was typed is still there', 'online&shelf=1', async (p) => {
    const go = (to) => mock(p, 'openAt', to)
    const at = async (name, what) => {
      await p.waitForSelector(`[data-stage-view="${name}"]`, { timeout: 2000 }).catch(() => {
        throw new Error(`${what} didn’t open`)
      })
      await p.waitForFunction(() => document.querySelectorAll('[data-stage-view]').length === 1)
    }
    await go('shelf')
    await at('shelf', 'the Shelf')
    const box = p.getByRole('textbox', { name: 'Text to keep' })
    await box.fill('half a sentence')
    await go('shelf')
    await p.waitForTimeout(300)
    equal(await box.inputValue(), 'half a sentence', 'on the Shelf already: the box holds')
    await go('clipboard')
    await at('clipboard', 'Clipboard')
    await go('devices')
    await at('settings', 'Settings')
    equal(await p.getByRole('tab', { name: 'Devices' }).getAttribute('aria-selected'), 'true', 'its tab Devices is chosen')
    // (in Settings already, on another tab)
    await p.getByRole('tab', { name: 'General' }).click()
    await go('devices')
    await p.waitForTimeout(200)
    equal(await p.getByRole('tab', { name: 'Devices' }).getAttribute('aria-selected'), 'true', 'from another tab, Devices is chosen')
    await go('send')
    await at('idle', 'Send')
    await go('nowhere')
    await p.waitForTimeout(200)
    await at('idle', 'the same screen')
  }],
  ['“portal:open” leaves a new name that’s being typed alone', 'online', async (p) => {
    await mock(p, 'openAt', 'devices')
    await key(p, 'More for Desk PC').click()
    await p.getByRole('menuitem', { name: 'Rename…' }).click()
    await p.getByRole('textbox', { name: 'New name' }).fill('Office P')
    await mock(p, 'openAt', 'devices')
    await p.waitForTimeout(300)
    equal(await p.getByRole('textbox', { name: 'New name' }).inputValue(), 'Office P', 'the field holds')
  }],

  // The first-time tips, which stand where a note would (Mission 12, items 34 and 40)
  ['the welcome’s Get started: each page shows its tip, once', 'online&shelf=1', async (p) => {
    await welcomeAgain(p, 'Get started')
    for (const place of ['Send', 'Clipboard', 'Shelf']) await tipOn(p, place, true)
    for (const place of ['Send', 'Clipboard', 'Shelf']) await tipOn(p, place, false)
  }, [552, 780], NO_TIPS_SEEN],
  ['the welcome’s Skip: no page shows one; Show tips again brings them back', 'online&shelf=1', async (p) => {
    await welcomeAgain(p, 'Skip, I’ll explore myself')
    for (const place of ['Send', 'Clipboard', 'Shelf']) await tipOn(p, place, false)
    await tipsAgain(p)
    for (const place of ['Send', 'Clipboard', 'Shelf']) await tipOn(p, place, true)
  }, [552, 780], NO_TIPS_SEEN],
  ['Show tips again on Help’s first page: the tips come, a finished delivery on screen or not', 'done-in&shelf=1', async (p) => {
    await tipsAgain(p)
    for (const place of ['Clipboard', 'Shelf']) await tipOn(p, place, true)
    await press(p, 'Send')
    await press(p, 'Done')
    await tipOn(p, 'Send', true)
  }],
  ['none while a delivery is under way', 'receiving&long=1&shelf=1', async (p) => {
    await tipsAgain(p)
    for (const place of ['Clipboard', 'Shelf', 'Send']) await tipOn(p, place, false)
  }],
  ['none over a page somebody writes on: opened before it comes, or while it’s there', 'online&shelf=1', async (p) => {
    const open = () => p.locator('[role="dialog"]').waitFor()
    // (one that had just come goes as the page comes: a moment)
    const none = async (what) => {
      await p.waitForTimeout(400)
      for (let i = 0; i < 20; i++, await p.waitForTimeout(100)) ok(!(await tip(p)), `${what}: “${await tip(p)}” is over the page`)
    }
    await press(p, 'Shelf')
    await press(p, 'Open as a page')
    await open()
    await none('opened before it comes')
    await press(p, 'Make it small')
    await tipOn(p, 'Shelf', true)
    await press(p, 'Open this item')
    await open()
    await none('opened while it’s there')
  }, [552, 780], NO_TIPS_SEEN],

  // The two switches
  ['Settings → General: Show pop-ups, and Say when a copy isn’t shared', 'online', async (p) => {
    await press(p, 'Settings')
    for (const [name, patch] of [['Show pop-ups', { showPopups: false }], ['Say when a copy isn’t shared', { sayNotShared: false }]]) {
      const it = p.getByRole('switch', { name })
      ok(await it.isChecked(), `“${name}” isn’t on to begin with`)
      await asked(p, '')
      await it.click({ force: true })
      await p.waitForTimeout(150)
      equal((await asked(p, 'portal_save_settings')).map((a) => a.patch), [patch], `“${name}” saves`)
      ok(!(await it.isChecked()), `“${name}” doesn’t show that it’s off`)
    }
    ok(await p.getByText('Small messages at the bottom of the screen while Ithmo isn’t in front').isVisible(), 'the line under Show pop-ups')
    // At the size Ithmo opens at, all of General is in view: the last keys stand clear of the fade at its lower edge
    for (const os of ['mac', 'win']) {
      await p.goto(`${base}?mock=online&os=${os}`)
      await press(p, 'Settings')
      await p.waitForTimeout(500)
      const foot = await p.getByRole('button', { name: 'Advanced', exact: true }).evaluate((k) => {
        let box = k
        while (!/auto|scroll/.test(getComputedStyle(box).overflowY)) box = box.parentElement
        return { clear: Math.round(box.getBoundingClientRect().bottom - k.getBoundingClientRect().bottom), hidden: box.scrollHeight - box.clientHeight }
      })
      ok(foot.clear >= 14 && foot.hidden <= 0, `${os}: Help, About and Advanced are under the fade: ${JSON.stringify(foot)}`)
    }
  }],
]

/* ---- The run ------------------------------------------------------------------------------ */

const problems = []
const queue = CASES.filter(([name]) => !only || name.includes(only)).map((c, i) => [c, ['mac', 'win'][i % 2], ['light', 'dark'][(i >> 1) % 2]])
const ran = queue.length
await Promise.all(
  Array.from({ length: Number(arg('jobs', '4')) }, async () => {
    for (let next = queue.shift(); next; next = queue.shift()) {
      const [[name, query, run, size = [552, 780], seen = '["send","clipboard","shelf"]'], os, theme] = next
      const page = await browser.newPage({ viewport: { width: size[0], height: size[1] }, colorScheme: theme })
      page.setDefaultTimeout(8000)
      try {
        await page.addInitScript(CLOCK)
        await page.addInitScript((seen) => localStorage.setItem('ithmo.tips.seen', seen), seen)
        // (the other computer is called Desk PC on both systems here: the words are what's looked at)
        await page.goto(`${base}?mock=${query}&os=${os}${query.includes('peer=') ? '' : '&peer=Desk PC'}`)
        // (one page in some thousands never begins on GitHub's Windows, as overlap.mjs and frames.mjs know:
        // it's said, and loaded once more. A second time it's a failure)
        await key(page, 'Settings').waitFor({ timeout: 30_000 }).catch(async () => {
          console.log(`  ${name} (${os}, ${theme}): nothing was there after 30 s, loaded once more; ${await page.evaluate(() => `${document.readyState}, ${document.body?.innerText.length} letters`).catch((e) => e.message)}`)
          await page.reload()
          await key(page, 'Settings').waitFor({ timeout: 45_000 })
        })
        await page.waitForTimeout(400)
        await run(page)
      } catch (e) {
        problems.push(`${name} (${os}, ${theme}): ${String(e.message ?? e).split('\n')[0]}`)
      } finally {
        await page.close()
      }
    }
  }),
)
await browser.close()
for (const p of problems) console.log(`✗ ${p}`)
if (!ran) console.log('✗ nothing was run: is --only misspelt?')
console.log(`\nwindow-note: ${ran} cases, ${problems.length} with something wrong`)
process.exit(problems.length || !ran ? 1 : 0)
