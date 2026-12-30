// What the Received screen's keys do and say, pressed in the browser preview (Mission 11 §4, §8.2):
//   - three keys on one line, in the smallest window too, and the picture opens the file, and so
//     does its name, also where there's no room for the picture;
//   - Copy answers on the key itself: "Copied" with a tick for a moment, and the key doesn't
//     change its width; then it's "Copy" again;
//   - what isn't there any more is said on this screen, near the key, not in the window's foot;
//   - the same with some of it gone: the rest is copied, and it says so;
//   - which names were taken is one press away, in a card that Esc closes;
//   - more than fifty at once: loose or together, there and back, and every time from now on;
//   - the first delivery ever: where files go, with the path of what's chosen; Done is an answer
//     too, and Help's key brings the question back;
//   - whatever is chosen, only the words change: the cards stay where they are;
//   - Settings has the same three pictures, and each saves what it says;
//   - what was added to a send: × turns red and nothing moves, and the keyboard is never lost;
//   - a delivery that's done shows from every page (Mission 12, item 10), not in the middle of somebody's
//     typing or press, and Done leads back to that page as it was.
// The core's own side is tested in crates/portal-core/tests/{copy,put_away}.rs.
//
// Usage: node scripts/with-dev-server.mjs scripts/received.mjs [--engine=chrome|webkit|msedge] [--only=words of a case]
import { chromium, webkit } from 'playwright'

const arg = (name, fallback) => process.argv.find((a) => a.startsWith(`--${name}=`))?.slice(name.length + 3) ?? fallback
const base = process.env.PORTAL_URL ?? 'http://localhost:5180/'
const engine = arg('engine', 'chromium')
const launcher = engine === 'webkit' ? webkit : chromium
const channel = engine === 'msedge' || engine === 'chrome' ? engine : undefined
const browser = await launcher.launch({ channel })
console.log(`engine: ${engine} ${browser.version()}`)

const problems = []
let checked = 0

/** The Received screen (or another), with `query` added to the preview's address */
async function received(os, theme, { query, mock = 'done-in', size = { width: 552, height: 780 } }) {
  const ctx = await browser.newContext({ viewport: size, colorScheme: theme })
  ctx.setDefaultTimeout(10_000) // (a key that isn't there is one line at the end, not half a minute)
  const page = await ctx.newPage()
  await page.goto(`${base}?mock=${mock}&os=${os}&theme=${theme}${query}`)
  const there = mock.startsWith('done') ? page.getByRole('heading', { name: 'Received' }) : page.getByRole('button', { name: 'Settings', exact: true })
  await there.waitFor({ timeout: 30_000 })
  await page.waitForTimeout(700) // the screen's own entrance
  return { ctx, page }
}

const copyKey = (page) => page.getByRole('button', { name: /^(Copy|Copied)$/ })
/** What a line on the screen says, and how far under the key's top it is (above it: negative) */
const line = (page, text) => page.getByText(text, { exact: true })

/** What the window has asked for since, by its name: ["portal_open_file"] */
const asked = (page) => page.evaluate(() => window.__mock.calls.splice(0).map((c) => [c.cmd, JSON.stringify(c.args)]))
const SMALLEST = { width: 420, height: 560 }

/** Three keys, of one size, on one line */
const threeKeys = async (page, no) => {
  const boxes = await Promise.all((await page.getByRole('button', { name: /^(Done|Copy|Open|Show in .*)$/ }).all()).map((b) => b.boundingBox()))
  const tall = boxes.map((b) => Math.round(b.height))
  if (boxes.length !== 3) no(`there are ${boxes.length}`)
  if (new Set(tall).size !== 1) no(`they are ${tall.join(', ')} px high`)
  if (new Set(boxes.map((b) => Math.round(b.y))).size !== 1) no('they don’t stand on one line')
}
/** Is this picture the chosen one? */
const settingsSaved = async (page) => (await asked(page)).filter(([cmd]) => cmd === 'portal_save_settings').map(([, args]) => JSON.parse(args).patch)
const chosen = (page, name) => page.getByRole('radio', { name, exact: true, checked: true }).waitFor({ timeout: 1500 })
const says = (page, text) => page.getByText(text).first().waitFor({ timeout: 1500 })
/** The person's words, not the browser's */
const attempt = async (no, steps) => {
  try {
    await steps()
  } catch (e) {
    no(String(e).split('\n')[0])
  }
}

/** The two that open the file: its picture and its name */
const openers = async (page) => {
  const both = page.locator('button[aria-label^="Open "]')
  return [both.first(), both.nth(1)]
}
/** By the mouse and by Enter it asks for that file, once */
const opens = async (page, key, what, no) => {
  for (const how of ['click', 'Enter']) {
    await asked(page)
    await (how === 'click' ? key.click() : key.press('Enter'))
    await page.waitForTimeout(80)
    const opened = (await asked(page)).filter(([cmd]) => cmd === 'portal_open_file')
    if (opened.length !== 1) no(`${what}, ${how}: it asked for ${opened.length} files`)
    else if (!opened[0][1].includes('The_Big_Kitchen')) no(`${what}, ${how}: it opened ${opened[0][1]}`)
  }
}
/** Each of the cards in turn: none of them moves, and neither does the picture over them */
const standStill = (names) => async (page, no) =>
  attempt(no, async () => {
    const where = () =>
      page.evaluate(() => [...document.querySelectorAll('[role="radio"], [data-hero], h2')].map((x) => [x.getAttribute('aria-label') ?? (x.textContent || 'the picture'), Math.round(x.getBoundingClientRect().y * 2) / 2, Math.round(x.getBoundingClientRect().height)]))
    const before = await where()
    for (const name of [...names, names[0]]) {
      await page.getByRole('radio', { name, exact: true }).click()
      await chosen(page, name)
      await page.waitForTimeout(260) // (there, and everything says so)
      const now = await where()
      const moved = before.filter(([, y, h], i) => now[i]?.[1] !== y || now[i]?.[2] !== h).map(([what, y], i) => `${what} from ${y} to ${now[i]?.[1]} px`)
      if (moved.length) return no(`“${name}” moves ${moved.join(', ')}`)
    }
  })
/** Its bar's own two seconds and a moment: a delivery that's done is there by then (item 10) */
const AT_ONCE = 2200
/** Two computers ask: the first one's files are taken. → which computers they were */
const firstIsAccepted = async (page) => {
  const peers = await page.evaluate(async () => {
    const { transfers } = await window.__TAURI_INTERNALS__.invoke('portal_snapshot')
    const asks = transfers.filter((t) => t.phase === 'offered' && t.direction === 'in')
    await window.__TAURI_INTERNALS__.invoke('portal_accept', { transferId: asks[0].id, always: false })
    return asks.map((t) => t.peerId)
  })
  await page.waitForTimeout(400)
  return peers
}
const TWO = ['Keep them together', 'Leave them loose']
const THREE = ['Ithmo folder', 'New folder each time', 'Loose']

const wanted = arg('only', '')
const CASES = [
  { name: 'three keys of one size on one line', query: '', everywhere: true, run: threeKeys },
  { name: 'three keys of one size on one line, in the smallest window', query: '&got=pdf', size: SMALLEST, everywhere: true, run: threeKeys },
  { name: 'three keys of one size on one line, in the smallest window with a question', mock: 'done-many', query: '', size: SMALLEST, everywhere: true, run: threeKeys },
  {
    name: 'the picture opens the file and so does its name, by the mouse and by Enter',
    query: '&got=pdf',
    run: async (page, no) => {
      const [picture, name] = await openers(page)
      if ((await picture.getAttribute('title')) !== 'Open') no('it doesn’t say “Open” under the pointer')
      for (const [what, key] of [['the picture', picture], ['its name', name]]) await opens(page, key, what, no)
    },
  },
  {
    name: 'where the picture has no room, the name opens it',
    mock: 'done-first',
    query: '&got=pdf',
    size: SMALLEST,
    run: async (page, no) => {
      const [picture, name] = await openers(page)
      if (await picture.isVisible()) no('the picture is there: this case shows nothing')
      await opens(page, name, 'its name', no)
    },
  },
  {
    name: 'it isn’t there any more: opening it says so',
    query: '&got=pdf&moved=1',
    run: (page, no) =>
      attempt(no, async () => {
        await (await openers(page))[0].click()
        await says(page, 'It isn’t in Downloads any more. It may have been moved or deleted.')
      }),
  },
  {
    name: 'a folder’s picture is only a picture',
    query: '&got=folder',
    run: async (page, no) => {
      if (await page.getByRole('button', { name: /^Open/ }).count()) no('there’s something to open')
    },
  },
  {
    name: 'the names that were taken stand in a card, and Esc closes only that',
    query: '&got=three&taken=3',
    run: (page, no) =>
      attempt(no, async () => {
        await says(page, '3 names were taken')
        const show = page.getByRole('button', { name: 'Show the names that were taken' })
        await show.click()
        const card = page.getByRole('dialog', { name: '3 names were taken' })
        await card.getByText('saved as “Notes (2).txt”').waitFor({ timeout: 1000 })
        await page.keyboard.press('Escape')
        await card.waitFor({ state: 'detached', timeout: 1000 })
        await page.getByRole('heading', { name: 'Received' }).waitFor({ timeout: 500 })
        if (!(await show.evaluate((el) => el === document.activeElement))) no('the focus isn’t back where it was')
      }),
  },
  {
    name: 'sixty names: the list scrolls in its card, and the title and Done stay',
    query: '&got=three&taken=60',
    run: (page, no) =>
      attempt(no, async () => {
        await page.getByRole('button', { name: 'Show the names that were taken' }).click()
        const card = page.getByRole('dialog', { name: '60 names were taken' })
        await card.getByText('…and 10 more').waitFor({ timeout: 1000 })
        await page.waitForTimeout(250)
        for (const x of [card.getByRole('heading'), card.getByRole('button', { name: 'Done' })]) {
          const b = await x.boundingBox()
          if (b.y < 0 || b.y + b.height > 780) no(`${await x.innerText()} is out of sight`)
        }
        const scrolls = await card.locator('ul').evaluate((ul) => ul.scrollHeight > ul.clientHeight && ul.tabIndex === 0)
        if (!scrolls) no('the keyboard can’t scroll the list')
      }),
  },
  ...[
    ['done-many', TWO],
    ['done-first', THREE],
  ].flatMap(([mock, names]) =>
    [
      ['', '&got=photo'],
      [', from a computer with a long name', '&got=photo&peer=DESKTOP-4F7K2Q'],
      [', in the smallest window', '&got=photo&peer=DESKTOP-4F7K2Q', SMALLEST],
    ].map(([when, query, size]) => ({ name: `${mock}: nothing moves whatever is chosen${when}`, mock, query, size, everywhere: true, run: standStill(names) })),
  ),
  {
    name: 'on their way there: the sign on the card turns',
    mock: 'done-many',
    query: '&moving=1',
    run: (page, no) =>
      attempt(no, async () => {
        await page.getByRole('radio', { name: 'Leave them loose' }).click()
        await page.waitForTimeout(500)
        const turns = await page.evaluate(() => document.getAnimations().filter((a) => a.playState === 'running' && a.effect?.target?.closest?.('[role="radio"]')).some((a) => a.effect.getComputedTiming().iterations === Infinity))
        if (!turns) no('it stands still')
      }),
  },
  {
    name: 'more than fifty: loose and back again, and everything says where they are',
    mock: 'done-many',
    query: '',
    run: (page, no) =>
      attempt(no, async () => {
        // Mission 12 §15: they're in one folder by themselves, and this is the way back
        await chosen(page, 'Keep them together')
        for (let twice = 0; twice < 2; twice++) {
          await page.getByRole('radio', { name: 'Leave them loose' }).click()
          await chosen(page, 'Leave them loose')
          await says(page, /saved in [Ss]am[\\/]Downloads$/)
          await page.getByRole('radio', { name: 'Keep them together' }).click()
          await chosen(page, 'Keep them together')
          await says(page, /saved in Downloads[\\/]From .+, 22 Dec/)
        }
        // By the keys too
        await page.keyboard.press('ArrowLeft')
        await chosen(page, 'Leave them loose')
      }),
  },
  {
    name: 'more than fifty: “Do this whenever…” remembers the picture that’s chosen, and follows it',
    mock: 'done-many',
    query: '',
    run: (page, no) =>
      attempt(no, async () => {
        const tick = async (on) => {
          // (its input lies under the drawn box, which WebKit won't press without `force`)
          await page.getByRole('checkbox', { name: 'Do this whenever more than 50 arrive' }).click({ force: true })
          await page.getByRole('checkbox', { name: 'Do this whenever more than 50 arrive', checked: on }).waitFor({ timeout: 1500 })
        }
        const box = page.getByRole('checkbox', { name: 'Do this whenever more than 50 arrive' })
        const saved = async () => (await settingsSaved(page)).map((patch) => patch.many)
        if (await box.isVisible()) no('it’s there while they’re where Settings puts them')
        await page.getByRole('radio', { name: 'Leave them loose' }).click()
        await chosen(page, 'Leave them loose')
        if ((await saved()).length) no('it’s remembered without being asked')
        await tick(true)
        await page.getByRole('radio', { name: 'Keep them together' }).click()
        await chosen(page, 'Keep them together')
        await tick(false)
        await tick(true)
        const what = (await saved()).join(', ')
        if (what !== 'loose, loose, folder') no(`it saved: ${what}`)
      }),
  },
  {
    name: 'the first delivery: what’s pressed is the setting, and its path is there',
    mock: 'done-first',
    query: '',
    run: (page, no) =>
      attempt(no, async () => {
        // (Mission 12 §16: fixed names, and the bar under them says which folder it is)
        await chosen(page, 'Loose')
        await says(page, /Files go to Downloads$/)
        await page.getByRole('radio', { name: 'Ithmo folder' }).click()
        await says(page, /Files go to Downloads[\\/]Ithmo$/)
        await says(page, /saved in Downloads[\\/]Ithmo$/)
        await page.getByRole('radio', { name: 'New folder each time' }).click()
        await says(page, /A new folder in it each time/)
        await page.getByRole('radio', { name: 'Loose', exact: true }).click()
        await says(page, /saved in [Ss]am[\\/]Downloads$/)
        // Its picture still opens it, where it is now
        await page.waitForTimeout(200)
        await asked(page)
        await page.getByRole('button', { name: 'Open Proposal.docx' }).first().click()
        await page.waitForTimeout(80)
        if (!(await asked(page)).some(([cmd, args]) => cmd === 'portal_open_file' && /Downloads.{1,2}Proposal\.docx/.test(args))) no('the picture opens another file, or none')
      }),
  },
  ...[
    ['Done without choosing is an answer too', async () => {}, true],
    ['Done after choosing says nothing more', (page) => page.getByRole('radio', { name: 'Ithmo folder' }).click(), false],
  ].map(([name, before, says]) => ({
    name: `the first delivery: ${name}`,
    mock: 'done-first',
    query: '',
    run: async (page, no) => {
      await before(page)
      await page.waitForTimeout(300)
      await asked(page)
      await page.getByRole('button', { name: 'Done', exact: true }).click()
      await page.waitForTimeout(100)
      const saved = JSON.stringify(await settingsSaved(page))
      if (saved !== (says ? '[{"placeAsked":true}]' : '[]')) no(`it saved ${saved}`)
    },
  })),
  {
    name: 'Help → Show tips again brings the first delivery’s question back',
    mock: 'online',
    query: '',
    run: (page, no) =>
      attempt(no, async () => {
        await page.getByRole('button', { name: 'Settings', exact: true }).click()
        await page.getByRole('button', { name: 'Help', exact: true }).click()
        await asked(page)
        await page.getByRole('button', { name: 'Show tips again' }).click()
        await page.waitForTimeout(100)
        const saved = await settingsSaved(page)
        if (!saved.some((patch) => patch.placeAsked === false)) no(`it saved ${JSON.stringify(saved)}`)
      }),
  },
  ...[
    ['done-first', 'on Received'],
    ['online', 'in Settings'],
  ].flatMap(([mock, place]) => {
    const there = async (page) => {
      if (mock !== 'online') return
      await page.getByRole('button', { name: 'Settings', exact: true }).click()
      await page.getByRole('tab', { name: 'Received files' }).click()
    }
    return [
      {
        name: `a folder of one’s own ${place}: the bar names it, in each of the three ways, and its key says Change…`,
        mock,
        query: '',
        run: (page, no) =>
          attempt(no, async () => {
            await there(page)
            await says(page, /Files go to Downloads$/)
            await page.getByRole('button', { name: 'Choose a folder…' }).click()
            await says(page, /Files go to Desktop[\\/]New arrivals$/)
            if (mock === 'done-first') await says(page, /saved in Desktop[\\/]New arrivals$/)
            await page.getByRole('radio', { name: 'Ithmo folder' }).click()
            await says(page, /Files go to New arrivals[\\/]Ithmo$/)
            await page.getByRole('radio', { name: 'New folder each time' }).click()
            await says(page, /Files go to Desktop[\\/]New arrivals$/)
            await page.getByRole('button', { name: 'Change…' }).waitFor({ timeout: 1500 })
          }),
      },
      {
        name: `the picker ${place} is closed again: nothing changes`,
        mock,
        query: '&dirs=none',
        run: (page, no) =>
          attempt(no, async () => {
            await there(page)
            await asked(page)
            await page.getByRole('button', { name: 'Choose a folder…' }).click()
            await page.waitForTimeout(200)
            await says(page, /Files go to Downloads$/)
            if ((await asked(page)).some(([cmd]) => cmd === 'portal_receive_into')) no('it changed the folder all the same')
          }),
      },
      {
        name: `a folder nothing can be saved in, ${place}: a note says so, and the old one stays`,
        mock,
        query: '&dirs=refused',
        run: (page, no) =>
          attempt(no, async () => {
            await there(page)
            await page.getByRole('button', { name: 'Choose a folder…' }).click()
            await page.getByText('Ithmo isn’t allowed to save in “New arrivals”.').waitFor({ timeout: 1500 })
            await says(page, /Files go to Downloads$/)
          }),
      },
    ]
  }),
  {
    name: 'Settings has the same pictures: each saves what it says, and so does the row for many at once',
    mock: 'online',
    query: '',
    run: (page, no) =>
      attempt(no, async () => {
        await page.getByRole('button', { name: 'Settings', exact: true }).click()
        await page.getByRole('tab', { name: 'Received files' }).click()
        await asked(page)
        const ways = page.getByRole('radiogroup', { name: 'Received files' })
        for (const name of ['Ithmo folder', 'New folder each time', 'Loose']) {
          await ways.getByRole('radio', { name, exact: true }).click()
          await ways.getByRole('radio', { name, exact: true, checked: true }).waitFor({ timeout: 1500 })
        }
        const many = page.getByRole('radiogroup', { name: 'More than 50 at once' })
        for (const name of ['Loose', 'One folder']) {
          await many.getByRole('radio', { name, exact: true }).click()
          await many.getByRole('radio', { name, exact: true, checked: true }).waitFor({ timeout: 1500 })
        }
        const saved = (await settingsSaved(page)).map((patch) => patch.receiveMode ?? patch.many).join(', ')
        if (saved !== 'app_folder, numbered, loose, loose, folder') no(`they saved: ${saved}`)
      }),
  },
  {
    name: 'Copy says “Copied” on the key, at the same width, for a moment',
    query: '',
    run: async (page, no) => {
      // (timed in the page itself: a busy computer hears of it late)
      const seen = await copyKey(page).evaluate(
        (key) =>
          new Promise((done) => {
            const of = () => ({ at: performance.now(), said: key.getAttribute('aria-label') ?? key.innerText.trim(), wide: key.getBoundingClientRect().width, icons: [...key.querySelectorAll('svg')].filter((x) => x.checkVisibility({ opacityProperty: true })).length })
            const all = [of()]
            const look = () => {
              const now = of()
              if (now.said !== all.at(-1).said) all.push(now)
              if (all.length === 3 || now.at - all[0].at > 5000) done(all)
              else requestAnimationFrame(look)
            }
            requestAnimationFrame(look)
            key.click()
          }),
      )
      const [before, during, after] = seen
      if (!during || !/Copied/.test(during.said)) return no(`the key never said “Copied”: ${seen.map((x) => x.said).join(', ')}`)
      if (!after) return no('it never went back to “Copy”')
      if (Math.abs(during.wide - before.wide) > 0.5) no(`the key’s width went from ${before.wide} to ${during.wide} px`)
      if (during.icons !== 1) no(`${during.icons} icons on the key`)
      const stayed = Math.round(after.at - during.at)
      // (it counts from the press; a slow computer shows it a little later, and takes it away on time)
      if (stayed < 900 || stayed > 2200) no(`it said so for ${stayed} ms, not about 1.5 s`)
      if (Math.abs(after.wide - before.wide) > 0.5) no('the key isn’t as wide as before')
    },
  },
  {
    name: 'moved or deleted: said here, and nothing was copied',
    query: '&moved=1',
    run: async (page, no) => {
      await copyKey(page).click()
      const said = line(page, 'They aren’t in Downloads any more. They may have been moved or deleted.')
      try {
        await said.waitFor({ timeout: 1000 })
      } catch {
        return no('it doesn’t say what happened')
      }
      if (await page.getByRole('button', { name: 'Copied' }).isVisible()) no('the key says “Copied”')
      const [a, b] = [await said.boundingBox(), await copyKey(page).boundingBox()]
      if (a.y + a.height > b.y) no('it’s said below the keys, away from what was pressed')
    },
  },
  {
    name: 'a part of it gone: the rest is copied, and it says so',
    query: '&moved=some',
    run: async (page, no) => {
      await copyKey(page).click()
      try {
        await page.getByRole('button', { name: 'Copied' }).waitFor({ timeout: 600 })
        await line(page, '1 of them isn’t in Downloads any more, so it wasn’t copied.').waitFor({ timeout: 600 })
      } catch (e) {
        no(String(e).split('\n')[0])
      }
    },
  },
  // Mission 12, item 10
  ...[
    ['Settings, on its Devices tab', async (page) => {
      await page.getByRole('button', { name: 'Settings', exact: true }).click()
      await page.getByRole('tab', { name: 'Devices' }).click()
    }, (page) => page.getByRole('tab', { name: 'Devices', selected: true })],
    ['Clipboard', (page) => page.getByRole('button', { name: 'Clipboard', exact: true }).first().click(), (page) => page.locator('[data-stage-view="clipboard"]')],
    ['the Shelf, with an item’s page open', async (page) => {
      await page.getByRole('button', { name: 'Shelf', exact: true }).first().click()
      await page.getByRole('button', { name: 'Open this item', exact: true }).first().click()
      // (the keyboard is in the text: read, not written)
      await page.getByRole('textbox', { name: 'Note' }).waitFor()
    }, (page) => page.getByRole('dialog', { name: 'Edit note' })],
    ['Help, with an answer open, scrolled', async (page) => {
      await page.getByRole('button', { name: 'Settings', exact: true }).click()
      await page.getByRole('button', { name: 'Help', exact: true }).first().click()
      await page.getByRole('button', { name: 'What is the Shelf?' }).click()
      await page.evaluate(() => (document.querySelector('[data-stage-view] [class*="paneBody"]').scrollTop = 260))
    }, (page) => page.getByText('A place to keep text you’ll want again.')],
    ['Details', (page) => page.getByRole('button', { name: 'Details', exact: true }).first().click(), (page) => page.locator('[data-stage-view="details"]')],
    ['History', (page) => page.getByRole('button', { name: 'History', exact: true }).first().click(), (page) => page.getByRole('heading', { name: 'History', exact: true })],
  ].map(([where, goes, there]) => ({
    name: `it comes over ${where}, and Done leads back`,
    query: '&shelf=1&clip=history&still=1',
    mock: 'receiving',
    run: async (page, no) => {
      const place = () => page.evaluate(() => [...document.querySelectorAll('[class*="paneBody"], [class*="setScroll"]')].filter((el) => el.offsetParent).map((el) => el.scrollTop).join())
      await goes(page)
      await there(page).waitFor({ timeout: 3000 })
      await page.waitForTimeout(500)
      const was = await place()
      await page.evaluate(() => window.__mock.finish())
      const done = page.getByRole('heading', { name: 'Received', exact: true })
      await done.waitFor({ timeout: AT_ONCE }).catch(() => no('Received doesn’t come at once'))
      // (it goes in 0.4 s; with few frames that takes longer)
      await there(page).waitFor({ state: 'hidden', timeout: 2500 }).catch(() => no('the page is still there, too'))
      await page.waitForTimeout(500)
      await page.getByRole('button', { name: 'Done', exact: true }).click()
      await there(page).waitFor({ timeout: 1500 }).catch(() => no('Done doesn’t lead back'))
      await done.waitFor({ state: 'hidden', timeout: 2500 }).catch(() => no('Received is still there'))
      if ((await place()) !== was) no(`it was scrolled to ${was}, and is at ${await place()}`)
      // …and there it stays, as a page like any other: Esc closes it
      await page.waitForTimeout(400)
      if (!(await there(page).isVisible())) no('the page goes again')
    },
  })),
  // The second look: by the keyboard it never came. (Enter on a key that goes with its page looked like a press that
  // never ends)
  {
    name: 'it comes over Settings that was opened by the keyboard',
    query: '&still=1',
    mock: 'many-mixed',
    run: async (page, no) => {
      await page.keyboard.press('Tab')
      await page.getByRole('button', { name: 'Settings', exact: true }).focus()
      await page.keyboard.press('Enter')
      const tab = page.getByRole('tab', { name: 'Devices' })
      await tab.waitFor()
      await tab.focus()
      await page.keyboard.press('Enter')
      await page.evaluate(() => window.__mock.finish('2'.repeat(32)))
      await page.getByRole('heading', { name: 'Received', exact: true }).waitFor({ timeout: AT_ONCE }).catch(() => no('Received doesn’t come at once'))
    },
  },
  ...[
    ['Settings', async (page) => page.getByRole('button', { name: 'Settings', exact: true }).click(), (page) => page.getByRole('tab', { name: 'Devices' })],
    ['History', async (page) => page.getByRole('button', { name: 'History', exact: true }).first().click(), (page) => page.getByRole('heading', { name: 'History', exact: true })],
    ['Help', async (page) => {
      await page.getByRole('button', { name: 'Settings', exact: true }).click()
      await page.getByRole('button', { name: 'Help', exact: true }).first().click()
    }, (page) => page.getByRole('heading', { name: 'Help', exact: true })],
  ].map(([where, goes, there]) => ({
    name: `it comes over ${where} while a question waits on the Send page, and the question is where it was`,
    query: '&still=1',
    mock: 'many-offers',
    run: async (page, no) => {
      const peers = await firstIsAccepted(page)
      await goes(page)
      await there(page).waitFor()
      await page.evaluate((peer) => window.__mock.finish(peer), peers[0])
      const received = page.getByRole('heading', { name: 'Received', exact: true })
      await received.waitFor({ timeout: AT_ONCE }).catch(() => no('it’s shown nowhere'))
      await page.getByRole('button', { name: 'Done', exact: true }).last().click()
      await there(page).waitFor({ timeout: 1500 }).catch(() => no('Done doesn’t lead back'))
      // (Send has a badge: one waits for an answer. Settings has no places, but Done)
      const send = page.locator('[aria-label="Places"]').getByRole('button', { name: /^Send/ })
      if (await send.count()) {
        if (!/1 waiting for your answer/.test(await send.innerHTML())) no('nothing on Send says that somebody waits')
        await send.click()
      } else await page.getByRole('button', { name: 'Done', exact: true }).first().click()
      await page.getByText(/wants to send/).first().waitFor({ timeout: 2000 }).catch(() => no('the question is gone'))
    },
  })),
  ...[
    ['the box is emptied with Backspace, to begin anew', async (page) => {
      await page.keyboard.type('Milk')
      for (let i = 0; i < 4; i++) await page.keyboard.press('Backspace')
    }],
    ['it has just been kept, for the next note', async (page) => {
      await page.keyboard.type('Milk')
      await page.keyboard.press(await page.evaluate(() => (/os=mac/.test(location.search) ? 'Meta+Enter' : 'Control+Enter')))
      await page.waitForFunction(() => document.querySelector('textarea').value === '')
    }],
  ].map(([what, writes]) => ({
    name: `it waits on the Shelf while somebody types: ${what}`,
    query: '&still=1&shelf=1',
    mock: 'receiving',
    run: async (page, no) => {
      await page.getByRole('button', { name: 'Shelf', exact: true }).first().click()
      const box = page.getByRole('textbox', { name: 'Text to keep' })
      await box.click()
      await writes(page)
      await page.evaluate(() => window.__mock.finish())
      await page.waitForTimeout(2600)
      const received = page.getByRole('heading', { name: 'Received', exact: true })
      if (await received.count()) return no('it comes in the middle of it')
      await page.keyboard.type('Eggs')
      if ((await box.inputValue()) !== 'Eggs') no(`the box says “${await box.inputValue()}”`)
      for (let i = 0; i < 4; i++) await page.keyboard.press('Backspace')
      // …and once nothing was typed for five seconds it comes
      await received.waitFor({ timeout: 6500 }).catch(() => no('it never comes'))
    },
  })),
  // The first walk on a Mac (item 39): it draws nothing while the window is closed or minimised
  {
    name: 'a page that’s turned while nobody sees the window is there at once when somebody opens it',
    query: '&still=1',
    mock: 'receiving',
    run: async (page, no) => {
      await page.addInitScript(() => {
        const [draws, waits] = [window.requestAnimationFrame.bind(window), []]
        window.requestAnimationFrame = (f) => (document.hidden ? waits.push(f) : draws(f))
        // (the browser's own animations stand still then, too)
        const [animates, stand] = [Element.prototype.animate, []]
        Element.prototype.animate = function (...how) {
          const it = animates.apply(this, how)
          if (document.hidden) [it.playbackRate] = [0, stand.push(it)]
          return it
        }
        window.shows = (on) => {
          Object.defineProperty(document, 'hidden', { configurable: true, get: () => !on })
          document.dispatchEvent(new Event('visibilitychange'))
          if (on) for (const f of waits.splice(0)) draws(f)
          if (on) for (const it of stand.splice(0)) it.playbackRate = 1
        }
      })
      await page.reload()
      await page.getByRole('heading', { name: /^Receiving from/ }).waitFor({ timeout: 10_000 })
      await page.waitForTimeout(700)
      const pages = () => page.evaluate(() => [...document.querySelectorAll('[data-stage-view]')].map((el) => `${el.querySelector('h1, h2, h3')?.textContent} at ${Math.round(getComputedStyle(el).opacity * 100)} %`).join(', '))
      await page.evaluate(() => window.shows(false))
      await page.evaluate(() => window.__mock.finish())
      await page.getByRole('heading', { name: 'Received', exact: true }).waitFor({ state: 'attached', timeout: 4000 }).catch(() => no('Received doesn’t come'))
      await page.waitForTimeout(300)
      if ((await pages()) !== 'Received at 100 %') no(`somebody who opens the window sees ${await pages()}`)
      await page.evaluate(() => window.shows(true))
      await page.waitForTimeout(700)
      if ((await pages()) !== 'Received at 100 %') no(`a moment later it’s ${await pages()}`)
      // …and it goes on turning pages as ever
      await page.getByRole('button', { name: 'Done', exact: true }).click()
      await page.getByRole('heading', { name: 'Received', exact: true }).waitFor({ state: 'detached', timeout: 2000 }).catch(() => no('Done doesn’t lead back'))
    },
  },
  // The review of Mission 12
  {
    name: 'it comes over Settings while a send goes on, and Done leads back, with the keyboard where it was',
    query: '&still=1',
    mock: 'many-mixed',
    run: async (page, no) => {
      const received = page.getByRole('heading', { name: 'Received', exact: true })
      await page.getByRole('button', { name: 'Settings', exact: true }).click()
      const tab = page.getByRole('tab', { name: 'Devices' })
      await tab.focus()
      await page.keyboard.press('Enter')
      await page.evaluate(() => window.__mock.finish('2'.repeat(32)))
      await received.waitFor({ timeout: AT_ONCE }).catch(() => no('Received doesn’t come at once'))
      await page.waitForTimeout(400)
      const at = () => page.evaluate(() => document.activeElement?.textContent?.trim() ?? '')
      if ((await at()) !== 'Received') no(`the keyboard is on “${await at()}”`)
      await page.getByRole('button', { name: 'Done', exact: true }).click()
      await page.getByRole('tab', { name: 'Devices', selected: true }).waitFor({ timeout: 1500 }).catch(() => no('Done doesn’t lead back'))
      await page.waitForTimeout(400)
      if ((await at()) !== 'Devices') no(`back in Settings, the keyboard is on “${await at()}”`)
    },
  },
  // Mission 12 §5: the first delivery ever has more than fifty: the question, and one line with the way back
  ...[552, 420].map((width) => ({
    name: `the first delivery ever, and so many at once: loose and together again, ${width} wide, and it’s no answer to the question`,
    query: '&items=427&still=1',
    mock: 'done-first',
    size: { width, height: width === 552 ? 780 : 560 },
    run: async (page, no) => {
      const key = (name) => page.getByRole('button', { name, exact: true })
      const body = page.locator('[data-asks="first"]').last()
      const shown = async (name) => (await key(name).count()) === 1 && key(name).isVisible()
      if (!(await shown('Leave them loose')) || (await page.getByRole('radio', { checked: true }).getAttribute('value')) === 'together') no('the line isn’t there')
      const fits = () => body.evaluate((el) => { const pane = el.parentElement; return pane.scrollHeight <= pane.clientHeight + 1 })
      if (!(await fits())) no('something has to scroll')
      await key('Leave them loose').click()
      await key('Keep them together').waitFor({ timeout: 1500 }).catch(() => no('it doesn’t offer the way back'))
      await page.locator('[data-many-line] span:visible', { hasText: 'loose in Downloads' }).waitFor({ timeout: 1500 }).catch(() => no('it doesn’t say where they are'))
      await key('Keep them together').click()
      await key('Leave them loose').waitFor({ timeout: 1500 }).catch(() => no('it isn’t together again'))
      // One of the pictures is the answer for what comes from now on, the one that's ticked already too: it moves
      // nothing of these (they'd lie in Downloads, all 427), and the line stays as it is
      for (const name of [/^Loose/, /^Ithmo folder/, /^New folder each time/, /^Loose/]) {
        await page.getByRole('radio', { name }).click()
        await page.waitForTimeout(400)
        if (!(await page.getByRole('radio', { name, checked: true }).count())) no(`${name} isn’t what’s chosen`)
        if (!(await shown('Leave them loose')) || (await page.locator('[data-many-line] span:visible', { hasText: 'loose in' }).count())) no(`${name} has moved them out of their folder`)
        if (!(await fits())) no(`with ${name} something has to scroll`)
      }
    },
  })),
  // Mission 12 §17, and its review: × on what was added to a send
  ...[552, 420].map((width) => ({
    name: `what was added: × turns red and nothing beside it moves, ${width} wide; the keyboard stays there until the last one, and is on the list’s own key then`,
    query: '&still=1',
    mock: 'added',
    size: { width, height: width === 552 ? 780 : 560 },
    run: async (page, no) => {
      const row = page.getByRole('button', { name: /^Remove (?!the )/ })
      const all = page.getByRole('button', { name: /^Remove the \d+ added/ })
      // (where everything in the list's box stands; what's hidden under the red key has its place)
      const places = () => page.evaluate(() => [...document.querySelector('[class*="_addedBox"]').parentElement.querySelectorAll('*')].filter((e) => !e.closest('[class*="_remove"], [class*="_spin"], svg')).map((e) => { const r = e.getBoundingClientRect(); return [e.className, Math.round(r.x), Math.round(r.y), Math.round(r.width)].join(' ') }).join('\n'))
      const turns = async (key, what) => {
        const before = await places()
        await key.first().click()
        await page.waitForTimeout(400)
        const now = (await places()).split('\n')
        const moved = before.split('\n').filter((line, i) => line !== now[i])
        if (moved.length) no(`${what}: ${moved.length} things move, ${moved[0]}`)
        if (!(await page.getByRole('button', { name: /: press again$/ }).count())) no(`${what}: it doesn’t ask`)
      }
      await turns(all, 'the line’s ×')
      await page.keyboard.press('Escape')
      const show = page.getByRole('button', { name: 'Show what was added' })
      await show.click()
      await page.waitForTimeout(600)
      // (it's open and stands still for eight frames: GitHub's Mac had hardly drawn one by then)
      await page.evaluate(async () => {
        const box = document.querySelector('[class*="_addedBox"]').parentElement
        const until = performance.now() + 8000
        for (let same = 0, last = ''; same < 8 && performance.now() < until; ) {
          await new Promise((done) => requestAnimationFrame(done))
          const { y, height } = box.getBoundingClientRect()
          const now = `${y} ${height}`
          same = now === last ? same + 1 : 0
          last = now
        }
      })
      await turns(row, 'a row’s ×')
      await page.keyboard.press('Escape')
      const has = () => page.evaluate(() => document.activeElement?.getAttribute('aria-label') ?? document.activeElement?.textContent)
      for (let left = await row.count(); left; left--) {
        await row.first().focus()
        await page.keyboard.press('Enter')
        await page.waitForTimeout(500)
        await page.keyboard.press('Enter')
        await page.waitForTimeout(500)
        const at = await has()
        if (left > 1 ? !/^Remove /.test(at) : !/^(Show all|Hide|Sending)/.test(at)) no(`with ${left - 1} left the keyboard is on ${at}`)
      }
    },
  })),
  {
    name: 'it comes over Settings where nothing had the keyboard, and after Done by the keyboard that’s on the title',
    query: '&still=1',
    mock: 'receiving',
    run: async (page, no) => {
      await page.getByRole('button', { name: 'Settings', exact: true }).click()
      await page.getByRole('tab', { name: 'Devices' }).waitFor()
      await page.evaluate(() => document.activeElement?.blur())
      await page.evaluate(() => window.__mock.finish())
      await page.getByRole('heading', { name: 'Received', exact: true }).waitFor({ timeout: AT_ONCE }).catch(() => no('Received doesn’t come at once'))
      await page.getByRole('button', { name: 'Done', exact: true }).focus()
      await page.keyboard.press('Enter')
      await page.getByRole('tab', { name: 'Devices' }).waitFor({ timeout: 1500 }).catch(() => no('Done doesn’t lead back'))
      await page.waitForTimeout(500)
      const at = await page.evaluate(() => (document.activeElement === document.body ? 'nothing' : document.activeElement?.textContent))
      if (at !== 'Settings') no(`the keyboard is on ${at}`)
    },
  },
  {
    name: 'on the Send page, with another transfer there, a note says that it arrived, and Show brings it up',
    query: '&still=1',
    mock: 'many-mixed',
    run: async (page, no) => {
      const received = page.getByRole('heading', { name: 'Received', exact: true })
      await page.evaluate(() => window.__mock.finish('2'.repeat(32)))
      const note = page.locator('[data-note-kind="note"]')
      await note.getByText('arrived').waitFor({ timeout: 4000 }).catch(() => no('nothing says that it arrived'))
      if (await received.count()) no('it takes the screen of what’s under way')
      if (!(await note.innerText()).replace(/\s/g, '').includes('Holidayvideo.mov')) no(`the note says “${await note.innerText()}”`)
      await note.getByRole('button', { name: 'Show', exact: true }).click()
      await received.waitFor({ timeout: 2000 }).catch(() => no('Show doesn’t bring it up'))
      // (it begins to fade with the frame in which Received comes, for 0.16 s; with few frames that takes longer)
      await note.waitFor({ state: 'detached', timeout: 2000 }).catch(() => no('the note is still there'))
      await page.getByRole('button', { name: 'Done', exact: true }).last().click()
      await received.waitFor({ state: 'detached', timeout: 2000 }).catch(() => no('Done doesn’t put it away'))
      if (await note.count()) no('the note is back')
    },
  },
  {
    name: 'it waits for a question that’s on the screen: no note over that, and Received once it’s answered',
    query: '&still=1',
    mock: 'many-offers',
    run: async (page, no) => {
      const peers = await firstIsAccepted(page)
      const ids = await page.evaluate(async () => (await window.__TAURI_INTERNALS__.invoke('portal_snapshot')).transfers.filter((t) => t.phase === 'offered' && t.direction === 'in').map((t) => t.id))
      await page.evaluate((peer) => window.__mock.finish(peer), peers[0])
      await page.waitForTimeout(1800)
      if (await page.locator('[data-note="arrived"]').count()) no('a note stands over the question, and its Show could bring nothing up')
      for (const id of ids) await page.evaluate((id) => window.__TAURI_INTERNALS__.invoke('portal_decline', { transferId: id }), id)
      await page.getByRole('heading', { name: 'Received', exact: true }).waitFor({ timeout: 3000 }).catch(() => no('once it’s answered Received doesn’t come'))
      if (await page.locator('[data-note="arrived"]').count()) no('and then a note says what’s on the screen')
    },
  },
  {
    name: 'one that was there already never comes over a page, whatever ends meanwhile',
    query: '&still=1',
    mock: 'many-mixed',
    run: async (page, no) => {
      await page.evaluate(() => window.__mock.finish('2'.repeat(32)))
      await page.locator('[data-note="arrived"]').waitFor({ timeout: 4000 }).catch(() => no('nothing says that it arrived'))
      await page.getByRole('button', { name: 'Settings', exact: true }).click()
      await page.getByRole('tab', { name: 'Devices' }).waitFor()
      // (every other one ends: from here on the first one could be on the Send page again)
      await page.evaluate(async () => {
        const { transfers } = await window.__TAURI_INTERNALS__.invoke('portal_snapshot')
        for (const t of transfers.filter((t) => t.phase !== 'completed')) await window.__TAURI_INTERNALS__.invoke('portal_cancel', { transferId: t.id })
      })
      await page.waitForTimeout(1500)
      if (!(await page.getByRole('tab', { name: 'Devices' }).isVisible())) no('something jumps over Settings, though nothing arrived')
    },
  },
  {
    name: 'it waits for somebody who types a name, and the name is still there',
    query: '&still=1',
    mock: 'receiving',
    run: async (page, no) => {
      const done = page.getByRole('heading', { name: 'Received', exact: true })
      const name = page.getByRole('textbox', { name: 'New name' })
      await page.getByRole('button', { name: 'Settings', exact: true }).click()
      await page.getByRole('tab', { name: 'Devices' }).click()
      await page.getByRole('button', { name: /^More for / }).first().click()
      await page.getByRole('menuitem', { name: 'Rename…' }).click()
      await name.fill('')
      await page.keyboard.type('Studio')
      await page.evaluate(() => window.__mock.finish())
      await page.waitForTimeout(3200)
      if (await done.count()) return no('it comes in the middle of a name')
      await page.keyboard.type(' two')
      if ((await name.inputValue()) !== 'Studio two') no('typing went on somewhere else')
      // A press on something else is still that press
      const tab = page.getByRole('tab', { name: 'Received files' })
      await tab.hover()
      await page.mouse.down()
      await page.waitForTimeout(500)
      if (await done.count()) no('it comes between the press and letting go')
      await page.getByRole('heading', { level: 3 }).first().hover()
      await page.mouse.up()
      await done.waitFor({ timeout: 2000 }).catch(() => no('it doesn’t come once the field is left'))
      await page.getByRole('button', { name: 'Done', exact: true }).click()
      await name.waitFor({ timeout: 1500 }).catch(() => no('back in Settings, the name’s field is gone'))
      if ((await name.inputValue()) !== 'Studio two') no(`the typed name is “${await name.inputValue()}”`)
    },
  },
  {
    name: 'it waits for a card that asks something',
    query: '&still=1',
    mock: 'receiving',
    run: async (page, no) => {
      const done = page.getByRole('heading', { name: 'Received', exact: true })
      await page.getByRole('button', { name: 'Settings', exact: true }).click()
      await page.getByRole('button', { name: 'Change', exact: true }).first().click()
      const card = page.locator('[data-sheet]')
      await card.waitFor()
      await card.locator('input').first().fill('Kitchen Mac')
      await page.evaluate(() => window.__mock.finish())
      await page.waitForTimeout(2800)
      await card.getByRole('radio', { name: 'Desktop' }).click()
      await page.waitForTimeout(500)
      if (await done.count()) return no('it comes over the card, and what was typed on it is gone')
      await asked(page)
      await card.getByRole('button', { name: 'Done', exact: true }).click()
      await done.waitFor({ timeout: 2000 }).catch(() => no('it doesn’t come once the card is closed'))
      if ((await settingsSaved(page))[0]?.deviceName !== 'Kitchen Mac') no('the name wasn’t saved')
    },
  },
]

// What stands where is looked at on both skins, light and dark; what a key does, once light and once dark
const LOOKS = [['mac', 'light'], ['win', 'dark'], ['mac', 'dark'], ['win', 'light']]
const queue = CASES.filter((c) => c.name.includes(wanted)).flatMap((c) => LOOKS.slice(0, c.everywhere ? 4 : 2).map((look) => ({ c, look })))
// (four pages side by side)
await Promise.all(
  Array.from({ length: 4 }, async () => {
    for (let next = queue.shift(); next; next = queue.shift()) {
      const { c, look } = next
      const { ctx, page } = await received(...look, c)
      checked++
      const no = (why) => problems.push(`${look.join(' ')}: ${c.name}: ${why}`)
      await attempt(no, () => c.run(page, no))
      await ctx.close()
    }
  }),
)

await browser.close()
if (problems.length) {
  console.error(problems.map((p) => `✗ ${p}`).join('\n'))
  process.exit(1)
}
console.log(`✓ ${checked} cases on the Received screen`)
