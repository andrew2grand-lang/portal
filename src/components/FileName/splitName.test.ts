import { describe, expect, it } from 'vitest'
import { splitName } from './splitName'

describe('a name that can be shortened in its middle', () => {
  it('keeps its type, and a few letters before it', () => {
    expect(splitName('Holiday in the mountains.mov')).toEqual(['Holiday in the moun', 'tains.mov'])
    expect(splitName('The_Big_Kitchen_Renovation_-_Final_Quote_2027.pdf', 9)[1]).toBe('uote_2027.pdf')
  })
  it('keeps the numbers of numbered ones apart', () => {
    expect(splitName('IMG_1789.HEIC')).toEqual(['IMG_178', '9.HEIC'])
    expect(splitName('Scan of the contract (12).pdf')[1]).toBe(' (12).pdf')
  })
  it('without a type, just its last letters; never more than half', () => {
    expect(splitName('Site photos')).toEqual(['Site p', 'hotos'])
    expect(splitName('Makefile')).toEqual(['Make', 'file'])
    expect(splitName('a.b')).toEqual(['a.', 'b'])
    expect(splitName('')).toEqual(['', ''])
  })
  it('a dot in a sentence is no type', () => {
    expect(splitName('Minutes of 3.November final')[1]).toBe('final')
  })
  it('never cuts through a letter', () => {
    expect(splitName('Holidays with 👩‍👩‍👧‍👦.txt', 1)).toEqual(['Holidays with ', '👩‍👩‍👧‍👦.txt'])
    expect(splitName('Holidays 👍🏽 yes.txt', 5)).toEqual(['Holidays ', '👍🏽 yes.txt'])
    // (an accent written as a letter of its own, as a Mac does)
    expect(splitName('A long resume\u0301.pdf', 1)).toEqual(['A long resum', 'e\u0301.pdf'])
  })
})
