/* The Shelf: what's kept on purpose, here and on your other computers (it's shared between one's
   own: each check looks at the second computer's Shelf, too). Its box, its rows, and the page as big
   as the card on which a new note and a kept item are written (§6). */
import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { mac, win } from '../lib/app.mjs'
import { sleep, until } from '../lib/wait.mjs'
import { closesNote, triesAgain } from './common.mjs'

const ITEM = ['this item', false]
const SECRET = ['this private item', true]

/** The empty box as ShelfBox.tsx measures it; then Ithmo is made to measure it again */
const MEASURED = `
  const area = document.querySelector('textarea'), box = area.parentElement.parentElement
  const css = getComputedStyle(area), was = area.style.cssText
  const high = (width) => ((area.style.cssText = 'height: 0; overflow: hidden; width: ' + width), area.scrollHeight - parseFloat(css.paddingTop))
  const facts = { text: area.value, tall: 'tall' in box.dataset, style: box.getAttribute('style'), line: css.lineHeight, narrow: high('calc(100% - 157px)'), wide: high('100%') }
  facts.wideWithoutTransition = high('100%; transition: none')
  facts.lessMotion = matchMedia('(prefers-reduced-motion: reduce)').matches
  area.style.cssText = was
  window.dispatchEvent(new Event('resize'))
  return facts`

export async function shelf(t) {
  const { page, check, studio, clipboard, system } = t
  const on = (name) => ({ name, place: 'Shelf' })
  const box = { name: 'Text to keep', role: 'field', place: 'Shelf' }
  const kept = async () => (await page.snap()).shelf
  const there = async () => (await studio.status()).shelf
  const whole = async (id) => page.invoke('portal_shelf_reveal', { id })
  const only = async (fits) => {
    const [mine, theirs] = [await kept(), await there()]
    return mine.length === 1 && theirs.length === 1 && mine[0].id === theirs[0].id && fits(mine[0], theirs[0])
  }
  const nothing = async () => !(await kept()).length && !(await there()).length
  /** The field that has the keyboard: what's in it, and is it drawn as dots? */
  const field = () => page.exec('const f = document.activeElement; return { text: f.value, dots: "secret" in f.dataset }')
  const holds = (text) => async () => (await field()).text === text
  const inBox = () => page.exec('const f = document.querySelector("textarea"); return { text: f.value, dots: "secret" in f.dataset }')
  const types = (where, text) => page.fill(where, text, 'what’s typed is there', holds(text))

  // ---- The page: a new note's, and a kept item's ----
  const made = (name, role) => ({ name, role, place: '“New note”' })
  const edit = (name, role) => ({ name, role, place: '“Edit note”' })
  const [newText, text] = [made('Note', 'field'), edit('Note', 'field')]
  /** Where the box has its arrows out (Mission 12, item 26) */
  const SMALL = 'Make it small'
  const closed = async () => !(await page.has({ name: SMALL, place: /^“(New|Edit) note”$/ }))
  const NOT_YET = 'Not saved yet'
  /** Whatever a check left open */
  const shut = () =>
    until('no page is open over the Shelf', async () => {
      const key = await page.has({ name: SMALL, place: /^“(New|Edit) note”$/ })
      if (!key) return true
      await page.tidy(key)
      return false
    })

  /** The Shelf is open, with nothing on it, or with this one item, and nothing in its box */
  const with_ = async (words, secret = false) => {
    await page.invoke('portal_shelf_remove', { ids: null })
    await t.go('Shelf', 'Shelf')
    await shut()
    await until('the Shelf is empty, here and there', nothing)
    if ((await inBox()).text) await types(box, '')
    if ((await page.find(on('Private'))).on) await page.tidy(await page.find(on('Private')))
    if (words === undefined) return null
    await page.invoke('portal_shelf_add', { name: '', text: words, private: secret })
    await until('it’s on the Shelf, here and there', () => only(() => true))
    await page.find(on(secret ? 'Open this private item' : 'Open this item'))
    return (await kept())[0].id
  }
  const opens = (secret, more = async () => true) =>
    page.press(on(secret ? 'Open this private item' : 'Open this item'), secret ? 'its page opens, without its text' : 'its page opens, with the whole text', async () => (await page.has(edit(SMALL))) && more())
  /** Is this text anywhere in the window, on screen or not? */
  const anywhere = (words) => page.exec('return document.documentElement.outerHTML.includes(arguments[0]) || [...document.querySelectorAll("textarea, input")].some((f) => f.value.includes(arguments[0]))', [words])

  // ---- The small box ----
  /** What Ithmo was told last: something private is typed here that isn't kept (a restart for an update would ask
      first), and what's written down of what isn't private */
  const unkept = async () => (await page.asked('portal_writing')).at(-1)?.on
  const draft = async () => (await page.asked('portal_keep_draft')).at(-1)?.draft.note
  await check('The Shelf: Add keeps what’s typed, here and on your other computer', async () => {
    await with_()
    await page.fill(box, 'Door code for Saturday', 'what’s typed is there, and Ithmo has it written down', async () => (await holds('Door code for Saturday')()) && (await draft()) === 'Door code for Saturday')
    await page.press(on('Add'), 'it’s on the Shelf here and there, and the box is free again', async () => (await only((a, b) => a.preview === 'Door code for Saturday' && b.preview === a.preview && !b.private)) && (await inBox()).text === '' && (await draft()) === '')
  })
  await check('Kept on the Shelf: the window says so', async () => {
    await with_()
    await types(box, 'Umbrella')
    await page.press(on('Add'), 'it says that it’s kept', () => page.says('Kept on the Shelf'))
  })
  await check('The Shelf: several lines: the box grows, and all of them are kept', async () => {
    await with_()
    const list = 'Milk\nEggs\nBread'
    const high = () => page.exec('return document.querySelector("textarea").getBoundingClientRect().height')
    const before = await high()
    await page.fill(box, list, 'the box is higher than one line', async () => (await holds(list)()) && (await high()) > before + 20)
    await page.press(on('Add'), 'all of it is on the Shelf, and the box is empty', async () => (await only(() => true)) && (await whole((await kept())[0].id)) === list && (await inBox()).text === '')
    const asBefore = async () => Math.abs((await high()) - before) < 3
    await until('the box is one line again', asBefore, 3000).catch(async (e) => {
      // Which is it: is it measured wrong, or not measured again?
      const facts = await page.exec(MEASURED)
      await sleep(500)
      throw new Error(`${e.message}; ${JSON.stringify(facts)}; measured again it’s ${(await asBefore()) ? 'right' : 'wrong'}`)
    })
  })
  await check('The Shelf: too long for it: it says so; private it can’t go anywhere; Send as a file sends it', async () => {
    await with_()
    await types(box, 'x')
    // (letters of two bytes, put in at once, in place of what's there: it takes 64 KB)
    const long = 'é'.repeat(33000)
    await page.exec('window.__e2e.type("é".repeat(33000))')
    await until('it says so', () => page.says('That’s too long for the Shelf.'))
    const file = on('Send as a file')
    await page.press(on('Private'), 'a private one doesn’t go as a file: only Add is there, and it waits', async () => (await page.has(on('Add')))?.off && !(await page.has(file)))
    await page.greyed(on('Add'), 'the text is too long')
    await page.press(on('Private'), 'it can go as a file again', async () => (await page.has(file))?.off === false)
    if (!(await nothing())) throw new Error('something was kept')
    // Turned down over there it's still here; the second time it's taken
    const goes = async () => {
      studio.now()
      let offered
      await page.press(file, 'the other computer is asked, and the box says where it is', async () => {
        offered ??= await studio.event('transfer', (x) => x.direction === 'in' && x.phase === 'offered', 5000)
        return (await page.says('It’s on its way as a file.')) && (await page.has(file))?.off
      })
      // (Ithmo gave the file its name: in the books it's an item like any other)
      t.ledger.calls('<item>', [offered.items[0].name])
      if ((await inBox()).text !== long) throw new Error('it’s gone from the box, and nobody has it yet')
      return offered.id
    }
    await goes()
    await studio.order('decline')
    await until('turned down, it’s still there, and can go again', async () => (await page.has(file))?.off === false && (await inBox()).text === long)
    // …and it's said here, with the way to the screen that shows it. (With another app in front it's a pop-up: its own part)
    const open = { name: 'Open', place: 'Note “Transfer stopped”' }
    const said = await until('a note says so', () => page.has(open), 5000).then(() => true, () => false)
    if (!said && !win && !mac) throw new Error('nothing says that it was turned down')
    if (said) {
      await page.press(open, 'the Send screen says it', () => page.says(/declined/))
      await t.go('Shelf', 'Shelf')
      await until('back on the Shelf the text is still in its box', async () => (await page.has(file))?.off === false && (await inBox()).text === long)
    }
    const id = await goes()
    await studio.order('accept')
    const { items, result } = await studio.event('transfer', (x) => x.id === id && x.phase === 'done', 30_000)
    if (readFileSync(join(result.savedTo, items[0].name), 'utf8') !== long) throw new Error('the file says something else')
    await until('it has arrived, and the box is empty', async () => (await inBox()).text === '')
    if (!(await nothing())) throw new Error('something was kept on the Shelf')
    await t.home()
  })
  await check('The Shelf: Private hides it; Ctrl or ⌘ with Enter adds it', async () => {
    await with_()
    const dots = async () => ({ on: (await page.find(on('Private'))).on, drawn: (await inBox()).dots })
    await page.press(on('Private'), 'what’s typed is dots', async () => (await dots()).on && (await dots()).drawn)
    await page.press(on('Private'), 'pressed again, it can be read', async () => !(await dots()).on && !(await dots()).drawn)
    await page.press(on('Private'), 'what’s typed is dots', async () => (await dots()).on)
    await types(box, 'hunter2-hunter2')
    await until('Ithmo knows that a private one would be lost, and never what it says', async () => (await unkept()) === true && !(await draft()))
    await page.key('Enter', [mac ? 'Meta' : 'Control'])
    await until('it’s kept as private, here and there', () => only((a, b) => a.private && b.private && !a.preview && !b.preview))
    if (await page.says('hunter2-hunter2')) throw new Error('it can be read on the screen')
  })
  // With real keys only the driver on Windows undoes and copies as a keyboard does
  if (win) {
    await check('The Shelf’s box: Ctrl+Z after a private note was kept doesn’t bring its text back', async () => {
      const undo = async () => {
        await page.key('z', ['Control'])
        await sleep(300)
        return inBox()
      }
      await with_()
      await types(box, 'only typed')
      if ((await undo()).text === 'only typed') throw new Error('Ctrl+Z undoes nothing here at all: this check can’t say anything')
      const back = []
      for (const [how, add] of [
        ['Ctrl+Enter', () => page.key('Enter', ['Control'])],
        ['Add, and a press in the box', async () => page.tidy(await page.find(on('Add')))],
      ]) {
        await with_()
        await page.press(on('Private'), 'the lock is closed', async () => (await page.find(on('Private'))).on === true)
        await types(box, 'violet-orbit-52')
        await add()
        await until('it’s kept as private, and the box is empty', async () => (await only((a, b) => a.private && b.private)) && (await inBox()).text === '')
        await page.tidy(await page.find(box))
        for (let times = 1; times <= 3; times++) {
          const now = await undo()
          if (now.text) back.push(`kept with ${how}, Ctrl+Z ${times}×: “${now.text}”, ${now.dots ? 'as dots' : 'readable'}`)
        }
      }
      await types(box, '')
      if (back.length) throw new Error(`it’s back in the box: ${back.join('; ')}`)
    })
    await check('The Shelf’s box: Ctrl+C and Ctrl+X in a private note mark the copy as private', async () => {
      await with_()
      await page.press(on('Private'), 'the lock is closed', async () => (await page.find(on('Private'))).on === true)
      for (const [key, words, left] of [
        ['c', 'copied-in-secret', 'copied-in-secret'],
        ['x', 'cut-in-secret', ''],
      ]) {
        await types(box, words)
        await page.key('a', ['Control'])
        await page.key(key, ['Control'])
        await until(`Ctrl+${key.toUpperCase()}: it’s on the clipboard with the mark that keeps it out of histories`, async () => {
          const now = await system.clipboard()
          return now.text === words && now.secret && (await inBox()).text === left
        })
      }
    })
  }

  // ---- A new note on its page ----
  await check('The Shelf: Open as a page, and small again, by its key and by Esc: the same note, typed on', async () => {
    await with_()
    let note = 'Plan for Sunday'
    await types(box, note)
    for (const out of ['its key', 'Esc']) {
      await page.press(on('Open as a page'), 'its page opens, with what was typed and the keyboard in it', async () => (await page.has(newText)) && holds(note)())
      note += `, ${out}`
      await types(newText, note)
      const small = async () => (await closed()) && (await inBox()).text === note && holds(note)()
      if (out === 'Esc') {
        await page.key('Escape')
        await until('Esc makes it small, and the keyboard is in the box, with all that was typed', small)
      } else await page.press(made(SMALL), 'the page goes, and the keyboard is in the box, with all that was typed', small)
    }
    if (!(await nothing())) throw new Error('something was kept')
  })
  await check('A new note on its page: Private, Reveal, Hide, Keep on Shelf', async () => {
    await with_()
    await page.press(on('Open as a page'), 'an empty page opens', async () => (await page.has(newText)) && holds('')())
    const note = 'Plan for Sunday\nBring the map'
    await types(newText, note)
    const dots = () => page.exec('return "secret" in document.querySelector("[role=dialog] textarea").dataset')
    await page.press(made('Private'), 'the lock is closed, and it’s dots', async () => (await page.find(made('Private'))).on === true && dots())
    await page.press(made('Reveal'), 'it can be read', async () => !(await dots()))
    await page.press(made('Hide'), 'it’s dots again', dots)
    await page.press(made('Keep on Shelf'), 'it’s kept as private, here and there; the page goes, and the box is empty', async () => (await only((a, b) => a.private && b.private)) && (await closed()) && (await inBox()).text === '')
    if ((await whole((await kept())[0].id)) !== note) throw new Error('it isn’t what was typed')
  })

  // ---- The rows ----
  await check('The Shelf: Reveal, Hide, and it hides by itself', async () => {
    await with_('hunter2-hunter2', true)
    const read = () => page.says('hunter2-hunter2')
    await page.press(on('Reveal this private item'), 'it can be read', read)
    await page.press(on('Hide this private item'), 'it can’t be read any more', async () => !(await read()))
    await page.press(on('Reveal this private item'), 'it can be read', read)
    await until('after a few seconds it’s hidden again', async () => !(await read()), 10_000)
  })
  /** Copy, in a row or on the item's page */
  const copies = async (key, words, secret) => {
    if (!clipboard) {
      await page.press(key, 'a note says that it can’t', () => page.notes('Not copied'))
      return triesAgain(t, 'Not copied', 'portal_shelf_copy')
    }
    await system.copy({ text: 'something else' })
    await page.press(key, 'it’s on the clipboard, a private one with the mark that keeps it out of histories', async () => {
      const now = await system.clipboard()
      if (now.text !== words) throw new Error(`the clipboard holds ${JSON.stringify(now.text)}`)
      return now.secret === secret && page.notes('Copied', secret ? 'Clipboard history leaves it out.' : 'Paste it anywhere.')
    })
  }
  await check('The Shelf: Copy', async () => {
    for (const [words, secret] of [
      ['Meet at the north door', false],
      ['swordfish-9', true],
    ]) {
      await with_(words, secret)
      await copies(on('Copy'), words, secret)
    }
  })
  /** × or Remove: nothing goes with the first press, and left alone it's what it was */
  const removes = async (key, what) => {
    const again = key(`Remove ${what}: press again`)
    const armed = () => page.press(key(`Remove ${what}`), 'it turns into a red Remove, and nothing is removed yet', async () => !!(await page.has(again)) && only(() => true))
    await armed()
    await until('left alone, it’s as it was', () => page.has(key(`Remove ${what}`)), 6000)
    if (!(await only(() => true))) throw new Error('it was removed by itself')
    await armed()
    await page.press(again, 'it’s gone, here and there', nothing)
    if (await page.says('Undo')) throw new Error('an Undo row came up (Mission 10 §5)')
  }
  for (const [what, secret] of [ITEM, SECRET])
    await check(`The Shelf: × of ${what} asks once more, then removes it here and there`, async () => {
      await with_('Not needed any more', secret)
      await removes(on, what)
    })
  await check('The Shelf: a double click on × leaves it red, and removes nothing', async () => {
    await with_('Still needed')
    await page.twice(on('Remove this item'))
    await until('it’s red', () => page.has(on('Remove this item: press again')), 1000)
    await until('left alone, it’s an × again', () => page.has(on('Remove this item')), 6000)
    if (!(await only((a, b) => a.preview === 'Still needed' && b.preview === a.preview))) throw new Error('it was removed')
  })
  await check('The Shelf: the right mouse button: Edit, Remove', async () => {
    await with_('Umbrella')
    const menu = (name) => ({ name, role: 'menuitem' })
    await page.menu('Umbrella')
    await page.press(menu('Edit'), 'its page opens', () => page.has(text))
    await page.key('Escape')
    await until('Esc closes the page', closed)
    await page.menu('Umbrella')
    await page.press(menu('Remove'), 'it’s gone, here and there', nothing)
  })

  // ---- A kept item on its page ----
  const untouched = async (id, words) => (await whole(id)) === words && only((a, b) => a.preview === words && b.preview === words)
  await check('An item’s page: only read, there’s nothing to undo or to save; changed: Undo changes', async () => {
    const id = await with_('Milk, eggs')
    await opens(false, holds('Milk, eggs'))
    for (const name of ['Undo changes', 'Save']) if (await page.has(edit(name))) throw new Error(`nothing was changed, and there’s a ${name}`)
    await types(text, 'Something else')
    await page.greyed(edit('Copy'), 'what’s typed isn’t kept yet')
    await page.press(edit('Undo changes'), 'what’s kept is on the page again, with the keyboard in it, and there’s nothing to save', async () => (await holds('Milk, eggs')()) && !(await page.has(edit('Save'))))
    await page.press(edit(SMALL), 'it’s small at once, and the item is as it was, here and there', async () => (await closed()) && !(await page.says(NOT_YET)) && untouched(id, 'Milk, eggs'))
  })
  await check('An item’s page: made small in the middle of a change: nobody is asked, its row says so, and it goes on', async () => {
    const id = await with_('Milk, eggs')
    await opens(false, holds('Milk, eggs'))
    await types(text, 'Milk')
    await page.key('Escape')
    await until('Esc makes it small, and its row says that it isn’t saved', async () => (await closed()) && page.says(NOT_YET))
    if (!(await untouched(id, 'Milk, eggs'))) throw new Error('something was saved')
    await opens(false, holds('Milk'))
    await page.press(edit('Save'), 'it’s saved, here and there, and its row says nothing more', async () => (await closed()) && !(await page.says(NOT_YET)) && untouched(id, 'Milk'))
  })
  await check('An item’s page: a new text and the lock, Save', async () => {
    const id = await with_('Milk, eggs')
    await opens(false, holds('Milk, eggs'))
    await types(text, 'Milk, eggs, bread')
    await page.press(edit('Private'), 'the lock is closed', async () => (await page.find(edit('Private'))).on === true)
    await page.press(edit('Save'), 'it’s kept so, here and there, and the window says so', async () => (await closed()) && (await whole(id)) === 'Milk, eggs, bread' && (await only((a, b) => a.private && b.private)) && page.says('Saved on the Shelf'))
  })
  await check('A private item’s page: its text comes with Reveal, and not before; Hide; the lock comes off', async () => {
    const secret = 'heron-lake-7'
    const id = await with_(secret, true)
    await opens(true)
    await sleep(500)
    if (await anywhere(secret)) throw new Error('its text is in the window before anybody pressed Reveal')
    await page.press(edit('Reveal'), 'it can be read, and the keyboard is in it', async () => (await holds(secret)()) && !(await field()).dots)
    const dots = () => page.exec('return "secret" in document.querySelector("[role=dialog] textarea").dataset')
    await page.press(edit('Hide'), 'it’s dots', dots)
    await page.press(edit('Reveal'), 'it can be read', async () => !(await dots()))
    await page.press(edit('Private'), 'the lock is open', async () => (await page.find(edit('Private'))).on === false)
    await page.press(edit('Save'), 'it isn’t private any more, here and there', async () => (await closed()) && (await whole(id)) === secret && only((a, b) => a.preview === secret && b.preview === secret && !b.private))
  })
  for (const [what, secret] of [ITEM, SECRET])
    await check(`The page of ${what}: Copy, and Remove after a second press`, async () => {
      await with_('Bring the umbrella', secret)
      await opens(secret)
      await copies(edit('Copy'), 'Bring the umbrella', secret)
      await removes(edit, what)
      await until('its page is gone, too', closed)
    })
  await check('An item’s page: somewhere else and back in the middle of a change: it’s still there', async () => {
    const id = await with_('Milk, eggs')
    await opens(false, holds('Milk, eggs'))
    await types(text, 'Milk, eggs, tea')
    await page.press({ name: 'Send', place: 'Places' }, 'the Send screen comes', () => page.on(`Send to ${studio.name}`))
    await page.press({ name: 'Shelf', place: 'Places' }, 'the page is there, with what was typed', async () => (await page.has(text)) && page.exec('return document.querySelector("[role=dialog] textarea").value === "Milk, eggs, tea"'))
    await page.press(edit('Save'), 'it’s kept', async () => (await closed()) && (await whole(id)) === 'Milk, eggs, tea')
  })

  // ---- The other computer has it too, and changes it meanwhile ----
  await check('An item’s page: changed on the other computer while it’s only read: the page follows', async () => {
    await with_('Meet at 5')
    await opens(false, holds('Meet at 5'))
    await studio.order('shelf-edit Meet at 6')
    await until('the page says what it is now', holds('Meet at 6'))
    if (await page.says('This was changed on another computer')) throw new Error('it warns, although nothing was typed here')
    await page.press(edit(SMALL), 'it’s small at once', closed)
  })
  await check('An item’s page: changed on the other computer while something is typed here: Save keeps both', async () => {
    const id = await with_('Meet at 5')
    await opens(false, holds('Meet at 5'))
    await types(text, 'Meet at 7')
    await studio.order('shelf-edit Meet at 6')
    await until('the page says so, and what was typed is there', async () => (await page.says('This was changed on another computer. Save keeps both.')) && holds('Meet at 7')())
    await page.press(edit('Save'), 'both are on the Shelf, here and there, and a note says so', async () => {
      const both = (all) => all.map((i) => i.preview).sort().join() === 'Meet at 6,Meet at 7' && all.find((i) => i.id === id)?.preview === 'Meet at 6'
      return (await closed()) && both(await kept()) && both(await there()) && page.notes('This was changed on another computer', 'Yours is kept beside it.')
    })
    await closesNote(t)
  })
  await check('An item’s page: removed on the other computer while something is typed here: it can be kept as a new one', async () => {
    const id = await with_('Meet at 5')
    await opens(false, holds('Meet at 5'))
    await types(text, 'Meet at 8')
    await studio.order('shelf-clear')
    await until('the page says so, and what was typed is there', async () => (await page.says('This isn’t on the Shelf any more.')) && holds('Meet at 8')())
    await page.press(edit('Keep on Shelf'), 'it’s on the Shelf, here and there', async () => (await closed()) && only((a, b) => a.id !== id && a.preview === 'Meet at 8' && b.preview === a.preview))
  })
  await check('The Shelf: what the other computer keeps is here, too', async () => {
    await with_()
    await studio.order('shelf Written on the other one')
    await until('it’s here, with where it’s from', async () => (await page.says('Written on the other one')) && page.says(new RegExp(`${studio.name} · `)))
    await sleep(300)
  })
  await with_().catch(() => {})
  await check('Files handed over while the Shelf is open: the send list comes, with them on it', async () => {
    await t.go('Shelf', 'Shelf')
    await t.handOver(t.files.file('handed over meanwhile.txt'))
    await until('it’s on the send list', async () => (await page.on('1 item')) && page.says('handed over meanwhile.txt'), 15_000)
  })
  await t.home()
}
