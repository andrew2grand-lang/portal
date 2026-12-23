/* The Shelf: what's kept on purpose, here and on your other computers (it's shared between one's
   own: each check looks at the second computer's Shelf, too). */
import { mac } from '../lib/app.mjs'
import { sleep, until } from '../lib/wait.mjs'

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

  /** The Shelf is open, with nothing on it, or with this one item */
  const with_ = async (text, secret = false) => {
    await page.invoke('portal_shelf_remove', { ids: null })
    await t.go('Shelf', 'Shelf')
    await until('the Shelf is empty, here and there', nothing)
    if (text === undefined) return null
    await page.invoke('portal_shelf_add', { name: '', text, private: secret })
    await until('it’s on the Shelf, here and there', () => only(() => true))
    await page.find(on(secret ? 'Open this private item' : 'Open this item'))
    return (await kept())[0].id
  }

  await check('The Shelf: Add keeps what’s typed, here and on your other computer', async () => {
    await with_()
    await page.fill(box, 'Door code for Saturday', 'what’s typed is there', () => page.exec('return document.activeElement.value === "Door code for Saturday"'))
    await page.press(on('Add'), 'it’s on the Shelf here and there, and the box is free again', async () => (await only((a, b) => a.preview === 'Door code for Saturday' && b.preview === a.preview && !b.private)) && page.exec('return document.querySelector("textarea").value === ""'))
  })
  await check('Kept on the Shelf, and off to another screen: the words at the foot have the way back', async () => {
    await with_()
    await page.fill(box, 'Umbrella', 'what’s typed is there', () => page.exec('return document.activeElement.value === "Umbrella"'))
    await page.press(on('Add'), 'it says that it’s kept', () => page.says('Kept on the Shelf.'))
    await t.go('Send', `Send to ${studio.name}`)
    await page.press({ name: 'Open the Shelf', place: 'Window' }, 'the Shelf opens', () => page.on('Shelf'))
  })
  await check('The Shelf: Private hides it; Ctrl or ⌘ with Enter adds it', async () => {
    await with_()
    const dots = async () => ({ on: (await page.find(on('Private'))).on, drawn: await page.exec('return "secret" in document.querySelector("textarea").dataset') })
    await page.press(on('Private'), 'what’s typed is dots', async () => (await dots()).on && (await dots()).drawn)
    await page.press(on('Private'), 'pressed again, it can be read', async () => !(await dots()).on && !(await dots()).drawn)
    await page.press(on('Private'), 'what’s typed is dots', async () => (await dots()).on)
    await page.fill(box, 'hunter2-hunter2', 'what’s typed is there', () => page.exec('return document.activeElement.value === "hunter2-hunter2"'))
    await page.key('Enter', [mac ? 'Meta' : 'Control'])
    await until('it’s kept as private, here and there', () => only((a, b) => a.private && b.private && !a.preview && !b.preview))
    if (await page.says('hunter2-hunter2')) throw new Error('it can be read on the screen')
  })
  await check('The Shelf: Reveal, Hide, and it hides by itself', async () => {
    await with_('hunter2-hunter2', true)
    const read = () => page.says('hunter2-hunter2')
    await page.press(on('Reveal this private item'), 'it can be read', read)
    await page.press(on('Hide this private item'), 'it can’t be read any more', async () => !(await read()))
    await page.press(on('Reveal this private item'), 'it can be read', read)
    await until('after a few seconds it’s hidden again', async () => !(await read()), 10_000)
  })
  await check('The Shelf: Copy', async () => {
    for (const [text, secret, said] of [
      ['Meet at the north door', false, 'Copied. Paste it anywhere.'],
      ['swordfish-9', true, 'Copied, kept out of clipboard history.'],
    ]) {
      await with_(text, secret)
      if (!clipboard) await page.press(on('Copy'), 'it says why it can’t', () => page.says('Couldn’t put it on the clipboard'))
      else
        await page.press(on('Copy'), 'it’s on the clipboard, a private one with the mark that keeps it out of histories', async () => {
          const now = await system.clipboard()
          if (now.text !== text) throw new Error(`the clipboard holds ${JSON.stringify(now.text)}`)
          return now.secret === secret && page.says(said)
        })
    }
  })
  for (const [what, secret] of [
    ['this item', false],
    ['this private item', true],
  ])
    await check(`The Shelf: × of ${what} asks once more, then removes it here and there`, async () => {
      await with_('Not needed any more', secret)
      const again = on(`Remove ${what}: press again`)
      await page.press(on(`Remove ${what}`), 'it turns into a red Remove, and nothing is removed yet', async () => !!(await page.has(again)) && only(() => true))
      await until('left alone, it’s an × again', () => page.has(on(`Remove ${what}`)), 6000)
      if (!(await only(() => true))) throw new Error('it was removed by itself')
      await page.press(on(`Remove ${what}`), 'it turns into a red Remove, and nothing is removed yet', () => page.has(again))
      await page.press(again, 'it’s gone, here and there', nothing)
      if (await page.says('Undo')) throw new Error('an Undo row came up (Mission 10 §5)')
    })

  const card = (name, role) => ({ name, role, place: 'Shelf, Edit on the Shelf' })
  const text = card('Text', 'field')
  const closed = async () => !(await page.has(text))
  await check('The Shelf: a press on an item opens it; Cancel changes nothing, Save does', async () => {
    const id = await with_('Milk, eggs')
    await page.press(on('Open this item'), 'its card opens, with the whole text', async () => (await page.has(text)) && page.exec('return document.activeElement.value === "Milk, eggs"'))
    await page.fill(text, 'Something else', 'the field takes it', () => page.exec('return document.activeElement.value === "Something else"'))
    await page.press(card('Cancel'), 'the card closes, and it’s as it was', async () => (await closed()) && (await whole(id)) === 'Milk, eggs')
    await page.press(on('Open this item'), 'its card opens, with the whole text', () => page.has(text))
    await page.fill(text, 'Milk, eggs, bread', 'the field takes it', () => page.exec('return document.activeElement.value === "Milk, eggs, bread"'))
    await page.press(card('Private'), 'the lock is closed', async () => (await page.find(card('Private'))).on === true)
    await page.press(card('Save'), 'it’s kept so, here and there', async () => (await closed()) && (await whole(id)) === 'Milk, eggs, bread' && only((a, b) => a.private && b.private))
    await page.press(on('Open this private item'), 'its card opens, with the whole text', () => page.exec('return document.activeElement.value === "Milk, eggs, bread"'))
    await page.press(card('Remove'), 'it’s gone, here and there', async () => (await closed()) && nothing())
  })
  await check('The Shelf: the right mouse button: Edit, Remove', async () => {
    await with_('Umbrella')
    const menu = (name) => ({ name, role: 'menuitem' })
    await page.menu('Umbrella')
    await page.press(menu('Edit'), 'its card opens', () => page.has(text))
    await page.key('Escape')
    await until('Esc closes the card', closed)
    await page.menu('Umbrella')
    await page.press(menu('Remove'), 'it’s gone, here and there', nothing)
  })
  await check('The Shelf: what the other computer keeps is here, too', async () => {
    await with_()
    await studio.order('shelf Written on the other one')
    await until('it’s here, with where it’s from', async () => (await page.says('Written on the other one')) && page.says(new RegExp(`${studio.name} · `)))
    await sleep(300)
  })
  // The Shelf's own page (Mission 11 §6) comes here
  await with_().catch(() => {})
  await t.home()
}
