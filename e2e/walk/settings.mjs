/* Settings as it is today: every row of its three tabs and of Advanced. A key is looked up in the
   core, and where that's cheap in what it's for: the other computer's list, a file that arrives. */
import { existsSync, readFileSync, statSync, utimesSync } from 'node:fs'
import { basename, dirname, join } from 'node:path'
import { endAtOnce, win } from '../lib/app.mjs'
import { sleep, until } from '../lib/wait.mjs'
import { list, picks } from './common.mjs'

const at = (tab) => (name, role) => ({ name, place: `Settings, ${tab}`, ...(role && { role }) })
const [general, devices, folder] = ['General', 'Devices', 'Received files'].map(at)
const advanced = (name, role) => ({ name, place: 'Advanced', ...(role && { role }) })

/** A switch: pressed, it's the other way round, on screen and in the core */
async function flips(t, want, field, what) {
  const before = (await t.page.me())[field]
  if (typeof before !== 'boolean') throw new Error(`the core has no ${field}: ${before}`)
  await t.page.press(want, what, async () => (await t.page.me())[field] === !before && (await t.page.find(want)).on === !before)
}

/** Another computer's files come without a question, for as long as `fn` takes */
async function taking(t, fn) {
  const { id } = t.studio
  await t.page.invoke('portal_set_incoming', { peerId: id, value: 'always' })
  try {
    return await fn()
  } finally {
    await t.page.invoke('portal_set_incoming', { peerId: id, value: 'ask' })
  }
}

/** What arrives while Settings is open shows over it (Mission 12, item 10): it's put away again, so that what follows
    finds the page as it was */
async function putsAway(t, at) {
  const { page, studio } = t
  if (!['Settings', 'Advanced'].includes(at)) return
  await until('Received comes over it', () => page.on('Received'), 8000)
  await page.press({ name: 'Done', place: 'Received' }, `${at} is there again`, async () => (await page.on(at)) && !(await t.transfer(studio)))
}

/** One file from there, without a question: where it's saved here */
async function arrives(t, path) {
  const at = await t.page.heading()
  await t.studio.send(path)
  const { result } = await until('it arrives', async () => {
    const x = await t.transfer(t.studio)
    return x?.direction === 'in' && x.phase === 'done' && x.items[0].name === basename(path) && x
  }, 20_000)
  await putsAway(t, at)
  return join(result.savedTo, basename(path))
}

/** What Windows has in its list, and what it does with it (Mission 12, item 45). The owner had tried it several
    times and took it for not opening: it starts quietly, and that stays */
async function startsWithWindows(t) {
  const { page, check, system } = t
  const own = general('Open at login', 'switch')
  const entry = () => system.ask('login entry')
  const shows = async (on) => (await page.has(own))?.on === on
  const right = /^"[^"]+\\Ithmo\.exe" --hidden$/
  const wait = (what, ask) => until(what, ask, 15_000)
  /** One Ithmo with its icon, and so many windows on screen */
  const one = async (windows) => {
    const { all } = await system.ask('ithmos')
    if (all.length !== 1 || all[0].icons !== 1 || all[0].shown !== windows) throw new Error(JSON.stringify(all.map(({ id, shown, icons }) => ({ id, shown, icons }))))
    return all[0]
  }
  await check('Open at login: the entry in Windows’ list has quotation marks round the path; started just so, Ithmo is there quietly', async () => {
    await t.settings()
    await page.press(own, 'Windows has it in its list', async () => right.test((await entry()).line ?? ''))
    const { line } = await entry()
    await t.endAndStart(async () => {
      await system.tray('Quit Ithmo')
      await wait('it isn’t running any more', () => !t.running())
      await system.ask('start line', { line })
      const quiet = await wait('one Ithmo is there, with its icon and no window', () => one(0))
      await sleep(2000)
      await one(0)
      await t.again()
      const opened = await wait('opened by a person, its window comes', () => one(1))
      if (opened.id !== quiet.id) throw new Error('it’s another Ithmo')
      endAtOnce(t.app)
    })
    await t.home()
  })
  await check('Open at login: turned off in Task Manager, it’s off here too, and on again with the switch', async () => {
    await t.settings()
    await until('the switch is on', () => shows(true))
    await system.ask('login entry off')
    await t.home()
    await t.settings()
    await until('the switch is off', () => shows(false))
    await page.press(own, 'Windows starts it again', async () => {
      const { line, off } = await entry()
      return right.test(line ?? '') && !off && shows(true)
    })
  })
  await check('Open at login: an entry of an older version gets its quotation marks at the next start; the switch takes it out', async () => {
    const { line } = await entry()
    await system.ask('login entry is', { line: line.replaceAll('"', '') })
    await t.quitAndStart()
    await wait('it has them', async () => (await entry()).line === line)
    await t.settings()
    await until('the switch is on', () => shows(true))
    await page.press(own, 'it’s out of Windows’ list', async () => !(await entry()).line && shows(false))
  })
  await t.home()
  await until('they’re connected again', async () => (await t.peer(t.studio)).online, 60_000)
}

export async function settings(t) {
  const { page, check, studio, files, system } = t

  await check('Settings: its key at the top opens it, Done closes it', async () => {
    await page.press({ name: 'Settings', place: 'Title bar' }, 'Settings opens', () => page.on('Settings'))
    await page.press({ name: 'Done', place: 'Settings' }, 'it closes', () => page.on(`Send to ${studio.name}`))
  })
  await check('Settings: its three tabs', async () => {
    await t.settings()
    for (const [name, shows] of [
      ['Devices', devices('Pair another computer')],
      ['Received files', folder('Ithmo folder', 'radio')],
      ['General', general('Check for updates')],
    ])
      await page.press({ name, role: 'tab', place: 'Settings' }, 'its rows are there', async () => (await page.has({ name, role: 'tab' }))?.on && page.has(shows))
  })

  // ---- General -------------------------------------------------------------
  await check('Check for updates; a beta looks for betas, without a switch for it', async () => {
    await t.settings()
    if (await page.says('Get test builds')) throw new Error('the switch is still on screen')
    if (!(await page.me()).testBuilds) throw new Error('a beta build doesn’t get test builds')
    const before = (await page.invoke('portal_update_status'))?.checkedMs ?? 0
    let now
    await page.press(general('Check for updates'), 'it looked once more', async () => ((now = await page.invoke('portal_update_status'))?.checkedMs ?? 0) > before, { ms: 30_000 })
    // (a newer one may be out by the time somebody runs this: then the line is about that)
    if (now.state === 'upToDate') await until('the line says what was found, and when', () => page.says(/You have the newest test version\. Checked at \d\d:\d\d\./), 3000)
  })
  await check('Shows as: a new name, and the other computer sees it', async () => {
    await t.settings()
    t.ledger.calls('<computer>', ['Reception'])
    for (const name of ['Reception', 'Front Desk']) {
      const sheet = /^“How others see/
      await page.press(general('Change'), 'the sheet with the name and the kind opens', () => page.has({ name: 'Name', role: 'field', place: sheet }))
      await page.fill({ name: 'Name', role: 'field', place: sheet }, name, 'the field takes it', () => page.exec('return document.activeElement.value === arguments[0]', [name]))
      await page.press({ name: 'Done', place: sheet }, 'it’s called so here and there', async () => (await page.me()).name === name && (await studio.status()).peers.some((p) => p.name === name))
    }
  })
  await check('Appearance: Dark, Light, System', async () => {
    await t.settings()
    const theme = () => page.exec('return document.documentElement.dataset.theme')
    for (const [name, value] of [
      ['Dark', 'dark'],
      ['Light', 'light'],
      ['System', 'system'],
    ])
      await page.press(general(name, 'radio'), 'the window looks so', async () => (await page.me()).appearance === value && (value === 'system' ? ['dark', 'light'] : [value]).includes(await theme()))
  })
  // Mission 10 §1.0: switching it froze the Windows app (a lock held across a native call from
  // another thread). In a row, without waiting between, the window must keep answering
  await check('Appearance, 28 times in a row: the window never stops answering', async () => {
    for (let round = 0; round < 4; round++)
      for (const value of ['light', 'dark', 'system', 'light', 'system', 'dark', 'system']) {
        await page.invoke('portal_save_settings', { patch: { appearance: value } })
        await until(`the core keeps ${value}`, async () => (await page.me()).appearance === value)
        if (value !== 'system') await until(`the page is ${value}`, async () => (await page.exec('return document.documentElement.dataset.theme')) === value)
        const began = Date.now()
        await page.exec('return 1')
        if (Date.now() - began > 4000) throw new Error(`the window took ${Date.now() - began} ms to answer after ${value}`)
      }
  })
  await check('Open at login: on, and off again', async () => {
    await t.settings()
    const isOn = () => page.invoke('plugin:autostart|is_enabled')
    if (await isOn()) throw new Error('it’s on before anybody turned it on')
    await page.press(general('Open at login', 'switch'), 'the system opens Ithmo at login', isOn)
    if (!(await page.says(win ? 'Starts quietly beside the clock' : 'Starts quietly in the menu bar'))) throw new Error('it doesn’t say that it starts quietly')
    await page.press(general('Open at login', 'switch'), 'the system doesn’t any more', async () => !(await isOn()))
  })
  if (win) await startsWithWindows(t)
  await check('Bring Ithmo forward when something arrives: off, and on again', async () => {
    await t.settings()
    for (const is of ['off', 'on']) await flips(t, general('Bring Ithmo forward when something arrives', 'switch'), 'bringForward', `what arrives ${is === 'on' ? 'brings the window forward' : 'leaves the window where it is'}`)
  })
  await check('Show pop-ups, and Say when a copy isn’t shared: off, and on again', async () => {
    // (what they do: popup.mjs)
    await t.settings()
    for (const is of ['off', 'on']) {
      await flips(t, general('Show pop-ups', 'switch'), 'showPopups', `what Ithmo says over other programs ${is === 'on' ? 'shows' : 'doesn’t show, but for the two questions'}`)
      await flips(t, general('Say when a copy isn’t shared', 'switch'), 'sayNotShared', `a private copy that stays here ${is === 'on' ? 'is' : 'isn’t'} said`)
    }
  })
  await check('The shortcut for Send clipboard: Cancel, Esc, a new one, and the old one back', async () => {
    await t.settings()
    const now = async () => (await page.invoke('portal_shortcut')).shortcut
    const before = await now()
    const listens = () => page.press(general('Change…'), 'it waits for the new shortcut', () => page.has(general('Cancel')))
    await listens()
    await page.press(general('Cancel'), 'the old one stays', async () => (await page.has(general('Change…'))) && (await now()) === before)
    await listens()
    await page.key('Escape')
    await until('Esc keeps the old one', async () => (await page.on('Settings')) && (await page.has(general('Change…'))) && (await now()) === before)
    await listens()
    await page.key('k', ['Control', 'Alt', 'Shift'])
    await until('the core has the new one', async () => (await now()) !== before && /K$/.test(await now()))
    await page.press(general(/^Use /), 'the shortcut it came with is back', async () => (await now()) === before && !(await page.has(general(/^Use /))))
  })
  await check('Settings: Help', async () => {
    await t.settings()
    await page.press(general('Help'), 'Help opens', () => page.on('Help'))
  })

  // ---- Devices -------------------------------------------------------------
  const more = async (line, what, happened) => {
    await page.press(devices(`More for ${(await t.peer(studio)).name}`), 'its small menu opens', () => page.has({ name: line, role: 'menuitem' }))
    await page.press({ name: line, role: 'menuitem' }, what, happened)
  }
  await check('Devices: Rename: Cancel, Save, Enter', async () => {
    await t.settings('Devices')
    t.ledger.calls('<computer>', ['Workshop'])
    const field = devices('New name', 'field')
    const named = async (name) => (await t.peer(studio)).name === name && !(await page.has(field))
    const fill = (name, how) => page.fill(field, name, how ? 'Enter keeps it' : 'the field takes it', () => (how ? named(name) : page.exec('return document.activeElement.value === arguments[0]', [name])), { enter: how })
    const open = () => more('Rename…', 'its name can be changed', () => page.has(field))
    await open()
    await fill('Somebody', false)
    await page.press(devices('Cancel'), 'it’s called as before', () => named('Studio'))
    await open()
    await fill('Workshop', false)
    await page.press(devices('Save'), 'it’s called so here', () => named('Workshop'))
    await open()
    await fill('Studio', true)
  })
  await check('Devices: Disconnect; Connect on the Send screen, and in the menu', async () => {
    const state = async (is) => {
      const p = await t.peer(studio)
      return p.disconnected === is && p.online === !is
    }
    for (const back of ['screen', 'menu']) {
      await t.settings('Devices')
      await more('Disconnect', 'nothing goes there any more; it stays paired', async () => (await state(true)) && (await t.peer(studio)).paired)
      if (back === 'menu') await more('Connect', 'they’re connected again', () => state(false))
      else {
        await page.press({ name: 'Done', place: 'Settings' }, 'the Send screen says it’s disconnected', () => page.on('Disconnected'))
        await page.press({ name: 'Connect', place: 'Disconnected' }, 'they’re connected again', async () => (await state(false)) && page.on(`Send to ${studio.name}`), { ms: 20_000 })
      }
    }
  })
  await check('Devices: Remove asks first; Keep', async () => {
    await t.settings('Devices')
    await more('Remove…', 'it asks first', () => page.has(devices('Keep')))
    await page.press(devices('Keep'), 'it stays paired', async () => (await t.peer(studio)).paired && !(await page.has(devices('Keep'))))
  })
  await check('Devices: incoming files: Always accept, Never, Ask', async () => {
    await t.settings('Devices')
    const choose = (name, value) => page.press(devices(name, 'radio'), 'the core does so with its files', async () => (await t.peer(studio)).incoming === value)
    await choose('Always accept', 'always')
    if (!existsSync(await arrives(t, files.file('without a question.txt')))) throw new Error('it isn’t there')
    await t.settings('Devices')
    await choose('Never', 'never')
    await studio.send(files.file('never.txt'))
    await studio.event('transfer', (x) => x.direction === 'out' && ['blocked', 'declined', 'failed'].includes(x.phase) || x.block, 10_000)
    if (existsSync(join(t.received, 'never.txt'))) throw new Error('it came all the same')
    await studio.order('cancel').catch(() => {})
    await t.settings('Devices')
    await choose('Ask', 'ask')
  })
  // (whatever became of that: the parts after this one count on being asked)
  await page.invoke('portal_set_incoming', { peerId: studio.id, value: 'ask' })
  await check('Devices: Someone else’s stops sharing the Shelf; Your computer shares it again', async () => {
    await t.settings('Devices')
    const is = (yours) => async () => {
      const p = await t.peer(studio)
      return p.yours === yours && p.shelf.mine === yours
    }
    await page.press(devices('Someone else’s', 'radio'), 'only files go there from now on', is(false))
    if ((await t.peer(studio)).clip.mine) throw new Error('the clipboard still goes there')
    await page.press(devices('Your computer', 'radio'), 'the Shelf is shared again, and it asks about the clipboard', is(true))
  })
  await check('Share your clipboard with it? Not now', async () => {
    await t.home()
    await page.press({ name: 'Not now', place: 'Window' }, 'nothing that’s copied goes there, and it doesn’t ask again', async () => {
      const { clip } = await t.peer(studio)
      return !clip.mine && !clip.ask && !(await page.has({ name: 'Not now', place: 'Window' }))
    })
    await page.invoke('portal_set_clip_sync', { peerId: studio.id, on: true })
  })
  await check('Devices: Pair another computer', async () => {
    await t.settings('Devices')
    await page.press(devices('Pair another computer'), 'it looks for more', () => page.on(/^(Pair another computer|No (other )?computers found)$/))
  })

  // ---- Received files ------------------------------------------------------
  if (system.folders)
    await check('Received files: Open shows the folder', async () => {
      await t.settings('Received files')
      await page.press(folder('Open'), 'the file manager shows this folder', async () => {
        const open = (await system.folders()).map((f) => f.path)
        if (!open.some((p) => basename(p) === basename(t.received))) throw new Error(`${system.name} shows ${JSON.stringify(open)}`)
        return true
      }, { ms: 20_000 })
      await system.closeFolders()
    })
  await check('Received files: Change… opens the system’s dialog', async () => {
    await t.settings('Received files')
    const before = (await page.me()).receiveDir
    await picks(t, folder('Change…'), true)
    if ((await page.me()).receiveDir !== before) throw new Error('closing the dialog changed the folder')
  })
  await check('Received files: the three ways, each with a file that comes', () =>
    taking(t, async () => {
      const where = async (name) => dirname(await arrives(t, files.file(name)))
      const choose = async (name, mode) => {
        await t.settings('Received files')
        // ("Loose" is one of the two for many at once, too, further down)
        await page.press({ ...folder(name, 'radio'), nth: 0 }, 'the next file goes there', async () => (await page.me()).receiveMode === mode)
        const { path } = (await page.line('Files go to')) ?? {}
        if (path !== (await page.me()).receiveDir) throw new Error(`the bar says ${path}`)
      }
      const is = (got, want) => {
        if (!(want instanceof RegExp ? want.test(got) : got === want)) throw new Error(`it went to ${got}, not ${want}`)
      }
      const one = { name: 'A folder for each computer', role: 'switch', place: 'Settings, Received files' }
      await choose('Ithmo folder', 'app_folder')
      is(await where('together.txt'), join(t.received, 'Ithmo'))
      await t.settings('Received files')
      await flips(t, one, 'folderPerDevice', 'each computer’s files get a folder of their own')
      is(await where('from there.txt'), join(t.received, 'Ithmo', `From ${studio.name}`))
      await t.settings('Received files')
      await flips(t, one, 'folderPerDevice', 'they’re all in one again')
      await choose('New folder each time', 'numbered')
      is(basename(await where('in a new one.txt')), new RegExp(`^Ithmo \\d{3} – from ${studio.name}$`))
      await choose('Loose', 'loose')
      is(await where('straight in.txt'), t.received)
    }),
  )
  await check('Received files: more than 50 at once: One folder, Loose, each with as many that come', () =>
    taking(t, async () => {
      const pages = [...Array(51).keys()].map((i) => files.file(`page ${String(i + 1).padStart(2, '0')}.txt`, 100 + i))
      let last
      // (it's One folder already: the other one first, and back)
      for (const [name, many, own] of [
        ['Loose', 'loose', false],
        ['One folder', 'folder', true],
      ]) {
        await t.settings('Received files')
        await page.press({ ...folder(name, 'radio'), nth: many === 'loose' ? 1 : 0 }, 'the core puts them there', async () => (await page.me()).many === many)
        await studio.send(...pages)
        const got = await until('they arrive', async () => {
          const x = await t.transfer(studio)
          return x?.direction === 'in' && x.phase === 'done' && x.items.length === pages.length && x.id !== last && x
        }, 30_000)
        last = got.id
        await putsAway(t, 'Settings')
        const { savedTo } = got.result
        if (own ? dirname(savedTo) !== t.received || !basename(savedTo).startsWith(`From ${studio.name}, `) : savedTo !== t.received) throw new Error(`${name}: they went to ${savedTo}`)
        if (!got.putAway?.many || got.putAway.answered) throw new Error(`${name}: Received doesn’t offer the other way`)
        const missing = pages.filter((p) => !existsSync(join(savedTo, basename(p))))
        if (missing.length) throw new Error(`${name}: these aren’t there: ${missing.join(', ')}`)
      }
    }),
  )
  await t.home()

  // ---- Advanced ------------------------------------------------------------
  await check('Advanced: opens, and Back', async () => {
    await t.settings()
    await page.press(general('Advanced'), 'its page opens', () => page.on('Advanced'))
    await page.press(advanced('Back'), 'back to the tabs', () => page.on('Settings'))
  })
  await check('Advanced: Leave out hidden system files: off they go along, on they stay here', async () => {
    const send = async (name) => {
      const path = files.folder(name, { 'real.txt': 20, '.DS_Store': 30, 'Thumbs.db': 40 })
      await list(t, path)
      studio.now()
      await page.press({ name: `Send to ${studio.name}` }, 'they go, and arrive', () => page.on('Sent'), { ms: 20_000 })
      const { savedTo } = (await studio.event('transfer', (x) => x.phase === 'done')).result
      await t.home()
      return ['.DS_Store', 'Thumbs.db'].filter((f) => existsSync(join(savedTo, name, f)))
    }
    await studio.order('incoming always')
    await t.settings('Advanced')
    await flips(t, advanced('Leave out hidden system files', 'switch'), 'skipJunk', 'they go along')
    const along = await send('With them')
    if (along.length !== 2) throw new Error(`turned off, only these went along: ${along.join(', ')}`)
    await t.settings('Advanced')
    await flips(t, advanced('Leave out hidden system files', 'switch'), 'skipJunk', 'they stay here')
    const still = await send('Without them')
    if (still.length) throw new Error(`turned on, these went along all the same: ${still.join(', ')}`)
    await studio.order('incoming ask')
  })
  await studio.order('incoming ask')
  await check('Advanced: Keep each file’s original dates: off it’s today, on it’s its own', () =>
    taking(t, async () => {
      const long = new Date('2019-05-04T10:20:30Z')
      const dated = async (name) => {
        const path = files.file(name)
        utimesSync(path, long, long)
        return Math.abs(statSync(await arrives(t, path)).mtimeMs - long.getTime()) < 3000
      }
      const key = advanced('Keep each file’s original dates', 'switch')
      await t.settings('Advanced')
      await flips(t, key, 'keepDates', 'what arrives has the date it arrived')
      if (await dated('today.txt')) throw new Error('turned off, it still has its old date')
      await t.home()
      await t.settings('Advanced')
      await flips(t, key, 'keepDates', 'what arrives keeps its own date')
      if (!(await dated('back then.txt'))) throw new Error('turned on, it has another date')
    }),
  )
  await t.home()
  await check('Advanced: the other switches: updates by themselves, the light around the window', async () => {
    await t.settings('Advanced')
    for (const is of ['off', 'on']) {
      await flips(t, advanced('Install updates automatically', 'switch'), 'autoUpdate', `updates ${is === 'on' ? 'go in by themselves' : 'wait for a press'}`)
      await flips(t, advanced('Light around the window while files move', 'switch'), 'edgeLight', `the light is ${is}`)
    }
  })
  const doctor = (name) => ({ name, place: 'Connection check' })
  const open = async () => {
    await t.settings('Advanced')
    await page.press(advanced('Connection check'), 'it says what Ithmo sees from here', async () => (await page.on('Connection check')) && (await page.snap()).doctor.length > 0)
  }
  await check('Advanced: Connection check, and its keys', async () => {
    await open()
    await page.press(doctor('Try again'), 'it looks once more', async () => (await page.asked('portal_retry')).length === 1 && (await page.on('Connection check')) && (await page.snap()).doctor.length > 0)
    await page.press(doctor('Type its address'), 'it asks for the address', () => page.on('Type its address'))
    await page.press({ name: 'Cancel', place: 'Type its address' }, 'it closes', () => page.on(`Send to ${studio.name}`))
    await open()
    await page.press(doctor('Close'), 'it closes', () => page.on(`Send to ${studio.name}`))
  })
  // A build that no installer put there has no rule in Windows Firewall, so both of its rows are here
  if (win)
    await check('Connection check: Open network settings, and Fix it for Windows Firewall', async () => {
      await open()
      await page.press(doctor('Open network settings'), 'Windows is asked for its settings, at the network, and they open', async () => {
        const [asked] = await page.asked('plugin:opener|open_url')
        if (asked?.url !== 'ms-settings:network-status') throw new Error(`it asked for ${JSON.stringify(asked)}`)
        return (await system.ask('programs')).names.includes('SystemSettings')
      }, { ms: 20_000 })
      await page.press(doctor('Fix it'), 'Windows Firewall lets Ithmo through, and it says so', async () => {
        if (!(await page.says('Fixed. Windows Firewall allows Ithmo again.'))) return false
        return (await page.snap()).doctor.some((c) => c.id === 'firewall' && c.status === 'pass') && !(await page.has(doctor('Fix it')))
      }, { ms: 60_000 })
      await page.press(doctor('Close'), 'it closes', () => page.on(`Send to ${studio.name}`))
    })
  await check('Advanced: Type its address: nobody there, and one that’s paired already', async () => {
    await t.settings('Advanced')
    await page.press(advanced('Type its address'), 'it asks for the address', () => page.on('Type its address'))
    const address = { name: 'The other computer’s IP address', role: 'field' }
    await page.fill(address, '127.0.0.1:9', 'it says that nobody answered', () => page.says('Nothing answered at 127.0.0.1.'), { enter: true, ms: 20_000 })
    await page.fill(address, studio.address, 'it says that they’re paired already', () => page.says('already paired'), { enter: true, ms: 20_000 })
  })
  await t.home()
  await check('Advanced: Save technical log: it’s in Downloads, and the file manager shows it', async () => {
    await t.settings('Advanced')
    await savesLog(t, advanced('Save technical log'))
  })
  await check('Advanced: Clear transfer history and Clear Shelf: Keep, then really', async () => {
    await page.invoke('portal_shelf_add', { name: '', text: 'Nothing lasts', private: false })
    if (!(await page.invoke('portal_history')).length) throw new Error('there’s nothing in History to clear')
    await t.settings('Advanced')
    for (const [open, yes, left] of [
      [/^Clear transfer history \(\d+\)…$/, 'Clear history', async () => (await page.invoke('portal_history')).length],
      ['Clear Shelf…', 'Clear Shelf', async () => (await page.snap()).shelf.length + (await studio.status()).shelf.length],
    ]) {
      const had = await left()
      await page.press(advanced(open), 'it asks first', () => page.has(advanced('Keep')))
      await page.press(advanced('Keep'), 'nothing is gone', async () => (await page.has(advanced(open))) && (await left()) === had)
      await page.press(advanced(open), 'it asks first', () => page.has(advanced(yes)))
      await page.press(advanced(yes), 'nothing is left', async () => (await left()) === 0 && !(await page.has(advanced(open))))
    }
  })
  await check('Advanced: Show the welcome again; there, Skip, I’ll explore myself', async () => {
    await t.settings('Advanced')
    await page.press(advanced('Show the welcome again'), 'the welcome is there', async () => (await page.on('Welcome to Ithmo')) && (await page.me()).firstRun === 'welcome')
    await page.press('Skip, I’ll explore myself', 'the welcome is over; nothing is forgotten', async () => (await page.me()).firstRun === 'done' && (await page.on(`Send to ${studio.name}`)) && (await t.peer(studio)).paired)
    // Mission 12, item 34: Skip means no tips (Get started has them: start.mjs)
    for (const [name, screen] of [['Clipboard', 'Copy here, paste there'], ['Shelf', 'Shelf']]) {
      await page.press({ name, place: 'Places' }, 'this screen opens', () => page.on(screen))
      await sleep(2000)
      const tip = await page.tip()
      if (tip) throw new Error(`${name} shows the tip “${tip.title}”`)
    }
  })
  await t.home()
}

/** Save technical log, wherever the key is: a new file in Downloads with what happened, and the file
    manager shows it */
export async function savesLog(t, want) {
  const { page, system } = t
  await page.press(
    want,
    'the log is a new file in Downloads, and the file manager shows it',
    async () => {
      const [asked] = (await page.asked('plugin:opener|reveal_item_in_dir')).flatMap((a) => a.paths ?? [a.path])
      if (!asked) throw new Error('nobody asked the file manager to show it')
      if (!/started as/i.test(readFileSync(asked, 'utf8'))) throw new Error(`${asked} doesn’t say what happened`)
      return !system.selected || (await system.selected()).some((p) => basename(p) === basename(asked))
    },
    { ms: 20_000 },
  )
  await system.closeFolders?.()
}
