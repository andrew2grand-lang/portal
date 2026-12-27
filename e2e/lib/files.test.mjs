import { appendFileSync, cpSync, mkdirSync, mkdtempSync, readFileSync, rmSync, statSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { expect, it, onTestFinished } from 'vitest'
import { Files, holds, same, whatsNew } from './files.mjs'
import { Ledger } from './keys.mjs'

const made = () => {
  const root = mkdtempSync(join(tmpdir(), 'files-'))
  onTestFinished(() => rmSync(root, { recursive: true }))
  const ledger = new Ledger()
  return { root, ledger, files: new Files(root, ledger) }
}

it('a copy is the same; one more byte, another name or one file fewer isn’t', () => {
  const { root, files } = made()
  const folder = files.folder('Plans', { 'one.txt': 10, 'deep/two.bin': 3_000_000 })
  const copy = join(root, 'copy')
  cpSync(folder, copy, { recursive: true })
  expect(same(folder, copy)).toBe(true)
  appendFileSync(join(copy, 'deep/two.bin'), 'x')
  expect(same(folder, copy)).toBe(false)
  expect(same(folder, files.folder('Fewer', { 'one.txt': 10 }))).toBe(false)
  expect(same(folder, join(root, 'nothing there'))).toBe(false)
  expect(same(join(root, 'nothing there'), join(root, 'nor there'))).toBe(false)
})

it('makes files of the size it was told, none like another, and tells the books their names', () => {
  const { files, ledger } = made()
  const [a, b] = [files.file('photo.jpg', 2_500_000), files.file('second.jpg', 2_500_000)]
  expect(statSync(a).size).toBe(2_500_000)
  expect(holds(a)).not.toBe(holds(b))
  expect(ledger.plain('Remove photo.jpg')).toBe('Remove <item>')
})

it('says what’s new in a folder since then: also what’s hidden, and an empty folder', () => {
  const { root: folder } = made()
  writeFileSync(join(folder, 'there before.txt'), 'x')
  const since = whatsNew(folder)
  expect(since()).toEqual([])
  mkdirSync(join(folder, '.ithmo-incoming'))
  mkdirSync(join(folder, 'Ithmo 12'))
  writeFileSync(join(folder, '.DS_Store'), '')
  expect(since()).toEqual(['.ithmo-incoming', 'Ithmo 12'])
  // (a folder that isn't there yet has nothing in it)
  expect(whatsNew(join(folder, 'not yet'))()).toEqual([])
})

it('a picture is one: a PNG and a JPEG, by the size they say', () => {
  const { files } = made()
  const [png, jpg] = [readFileSync(files.picture('one.png')), readFileSync(files.picture('two.jpg'))]
  expect(png.subarray(1, 4).toString()).toBe('PNG')
  expect([png.readUInt32BE(16), png.readUInt32BE(20)]).toEqual([48, 32])
  expect([...jpg.subarray(0, 2), ...jpg.subarray(-2)]).toEqual([0xff, 0xd8, 0xff, 0xd9])
  expect(readFileSync(files.picture('three.jpg')).equals(jpg)).toBe(false)
})
