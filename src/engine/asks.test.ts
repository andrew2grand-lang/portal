import { describe, expect, it } from 'vitest'
import { askWords } from './asks'

describe('what a transfer asks', () => {
  it('names the file that is gone, and says it goes on by itself', () => {
    expect(askWords({ why: 'gone', name: 'holiday.mov', more: 0 }, 'this Mac')).toEqual({
      line: '“holiday.mov” isn’t on this Mac any more.',
      next: 'Once it’s back it goes on, by itself or with Send again.',
      key: 'Send again',
    })
    expect(askWords({ why: 'gone', name: 'IMG_1.HEIC', more: 3 }, 'this PC').line).toBe('“IMG_1.HEIC” and 3 more aren’t on this PC any more.')
  })
  it('says what Send again does with a file that changed', () => {
    const a = askWords({ why: 'changed', name: 'plan.key' }, 'this Mac')
    expect(`${a.line} ${a.next}`).toBe('“plan.key” changed while Ithmo was closed. Send again sends it as it is now.')
  })
  it('names the folder that isn’t there, on the receiver', () => {
    expect(askWords({ why: 'away', name: 'Stick' }, 'this PC')).toEqual({
      line: 'The folder “Stick” isn’t there, so nothing can be saved.',
      next: 'Once it’s back it goes on, by itself or with Resume.',
      key: 'Resume',
    })
  })
  it('asks before a third try', () => {
    expect(askWords({ why: 'twice' }, 'this Mac').key).toBe('Resume')
  })
})
