// What stands on the keys (Mission 12, items 41 and 9), read in the source of everything somebody can press:
//   - no question mark on any key, anywhere ("we must drop the question mark"). A whole sentence that asks
//     something keeps its own: a question over the keys, and the questions in Help, which open;
//   - a key that ends or deletes something after a question, or with its second press, is the one red: solid,
//     white words. The list below is all of them, and a new one that isn't on it fails here.
// That the red can be read is tokens.test.ts's.
import { readdirSync, readFileSync } from 'node:fs'
import { join } from 'node:path'
import ts from 'typescript'
import { describe, expect, it } from 'vitest'

const root = join(import.meta.dirname, '..')
const under = (dir: string, ends: RegExp): string[] =>
  readdirSync(join(root, dir), { recursive: true, encoding: 'utf8' })
    .map((f) => `${dir}/${f.replaceAll('\\', '/')}`)
    .filter((f) => ends.test(f) && !/\.test\.|\/legacy\/|\/dev\//.test(f))
    .sort()

interface Pressed {
  file: string
  /** Everything it can be called: its words, what a screen reader says, what shows under the pointer */
  names: string[]
  /** The code of its opening tag, and all of it */
  tag: string
  code: string
}

/** What a constant says (`const SPEED_REPORT = '…'`), by its name: such words stand on a key without being written there */
const constants = (text: string): [string, string][] => [...text.matchAll(/\bconst ([A-Z][A-Z0-9_]+)(?:: [^=\n]+)? = (['"`])((?:(?!\2)[^\n])*)\2/g)].map((m) => [m[1], m[3]])
const SAYS = new Map(under('src', /\.tsx?$/).flatMap((f) => constants(readFileSync(join(root, f), 'utf8'))))

/** The words in a piece of code: texts, the fixed parts of a text with something in it, and what a constant says */
function words(node: ts.Node, says = SAYS): string[] {
  const found: string[] = []
  const look = (n: ts.Node) => {
    if (ts.isStringLiteralLike(n) || ts.isJsxText(n)) found.push(n.text)
    else if (ts.isIdentifier(n) && says.has(n.text)) found.push(says.get(n.text)!)
    else if (ts.isTemplateExpression(n)) found.push(n.head.text + n.templateSpans.map((s) => `…${s.literal.text}`).join(''))
    // (what's compared, or a style's name, is on no key)
    else if (ts.isBinaryExpression(n) && /^[!=]==?$/.test(n.operatorToken.getText())) return
    if (ts.isJsxAttribute(n) && !/^(aria-label|title|label)$/.test(n.name.getText())) return
    ts.forEachChild(n, look)
  }
  look(node)
  return found.map((t) => t.replace(/\s+/g, ' ').trim()).filter(Boolean)
}

const KEYS = /^(Key|button|a|motion\.button|TwiceKey|Switch)$/

/** Every key in this code: what's drawn as one, and the entries of menus and notes (`{ label: … }`, `key('…')`) */
function pressed(file: string, text: string, says = SAYS): Pressed[] {
  const source = ts.createSourceFile(file, text, ts.ScriptTarget.Latest, true, file.endsWith('x') ? ts.ScriptKind.TSX : ts.ScriptKind.TS)
  const all: Pressed[] = []
  const look = (n: ts.Node) => {
    const tag = ts.isJsxElement(n) ? n.openingElement : ts.isJsxSelfClosingElement(n) ? n : undefined
    if (tag && KEYS.test(tag.tagName.getText())) all.push({ file, names: words(n, says), tag: tag.getText(), code: n.getText() })
    else if (ts.isPropertyAssignment(n) && n.name.getText() === 'label') all.push({ file, names: words(n.initializer, says), tag: '', code: n.parent.getText() })
    else if (ts.isCallExpression(n) && n.expression.getText() === 'key' && n.arguments.length) all.push({ file, names: words(n.arguments[0], says), tag: '', code: n.getText() })
    ts.forEachChild(n, look)
  }
  look(source)
  return all
}

const all = under('src', /\.tsx?$/).flatMap((f) => pressed(f, readFileSync(join(root, f), 'utf8')))
const asks = (list: Pressed[]) => list.flatMap(({ file, names }) => names.filter((n) => n.includes('?')).map((n) => `${file}: ${n}`))

describe('no key has a question mark', () => {
  it('one is found wherever it stands', () => {
    const like = (code: string) => asks(pressed('x.tsx', code)).length
    expect(like('<Key onClick={go}>Remove?</Key>')).toBe(1)
    expect(like('<Key>{armed ? "Clear all?" : "Clear all"}</Key>')).toBe(1)
    expect(like('<button aria-label={`Remove ${name}?`} />')).toBe(1)
    expect(like("const menu = [{ label: 'Remove?', onSelect: remove }]")).toBe(1)
    expect(like("const k = key('Send anyway?', again)")).toBe(1)
    // …also where a constant says it (the ⓘ's "Seems far too slow? Report it")
    const says = new Map(constants("export const ASKS = 'Too slow? Report it'"))
    expect(asks(pressed('x.tsx', '<button type="button">{ASKS}</button>', says)).length).toBe(1)
    expect(asks(pressed('x.tsx', '<p>{ASKS}</p>', says)).length).toBe(0)
    // …and a question over the keys is left alone, and a condition
    expect(like('<div><p>Clear the Shelf?</p><Key>{is === "a?" ? "Keep" : "Clear Shelf"}</Key></div>')).toBe(0)
  })
  it('in the window, the small window and the pop-up', () => {
    expect(all.length).toBeGreaterThan(150)
    expect(asks(all)).toEqual([])
  })
  it('in what Rust puts on a key: a message’s, the menu’s beside the clock', () => {
    const rust = ['src-tauri/src', 'crates/portal-core/src'].flatMap((dir) => under(dir, /\.rs$/)).flatMap((file) => {
      const text = readFileSync(join(root, file), 'utf8').split('#[cfg(test)]')[0]
      return [...text.matchAll(/(?:label:|=>|Line::Item\([^"]*|MenuItem::with_id\([^"]*)\s*"([^"\n]*\?)"/g)].map((m) => `${file}: ${m[1]}`)
    })
    expect(rust).toEqual([])
  })
})

/** What ends or deletes something after a question (or with its second press): the file, and the words on the key */
const RED: [string, string][] = [
  ['src/window/QuitAsk.tsx', 'Quit anyway'],
  ['src/window/RestartAsk.tsx', 'Restart anyway'],
  ['src/window/stage/Settings.tsx', 'Clear history'],
  ['src/window/stage/Settings.tsx', 'Remove'],
  ['src/window/stage/Shelf.tsx', 'Clear Shelf'],
  // (its × or its word, on a row and on an item's page: red for the second press)
  ['src/window/stage/ShelfParts.tsx', 'Remove'],
  ['src/window/stage/Transfer.tsx', 'Stop sending'],
  ['src/window/stage/Transfer.tsx', 'Stop receiving'],
  ['src/window/stage/TransferList.tsx', 'Stop'],
  // (a key that asks with its own red: History's "Clear all")
  ['src/window/stage/TwiceKey.tsx', '{label}'],
]
const isRed = (k: Pressed) => /variant=(?:"remove"|\{[^}]*'remove'[^}]*\})/.test(k.tag)
const called = (k: Pressed, name: string) => (name.startsWith('{') ? k.code.includes(name) : k.names.includes(name))

describe('the key that ends or deletes something after a question is the one red', () => {
  for (const [file, name] of RED)
    it(`${file.split('/').at(-1)}: ${name}`, () => {
      expect(all.filter((k) => k.file === file && k.tag.startsWith('<Key') && isRed(k) && called(k, name)).length).toBeGreaterThan(0)
    })
  it('nothing else is that red, and no answer to a question has another colour', () => {
    const unlisted = all.filter(isRed).filter((k) => !RED.some(([file, name]) => k.file === file && called(k, name)))
    expect(unlisted.map((k) => `${k.file}: ${k.tag}`)).toEqual([])
    // useAsk.ts: `sure(…)` is the answer that does it
    const answers = all.filter((k) => /\bsure\(/.test(k.tag))
    expect(answers.length).toBeGreaterThanOrEqual(4)
    expect(answers.filter((k) => !isRed(k)).map((k) => `${k.file}: ${k.names.join(' ')}`)).toEqual([])
  })
})
