import { appendFileSync, cpSync, mkdtempSync, rmSync, statSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { expect, it, onTestFinished } from 'vitest'
import { Files, holds, same } from './files.mjs'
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
