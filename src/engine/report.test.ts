/* "Report a problem" (Mission 11 §11.2): what's in the text box when the sheet opens, where
   Ithmo knows it already, and what happens with the finished report. */
import { describe, expect, it } from 'vitest'
import { fileName, slowWords, stoppedWords } from './report'

describe('what Ithmo already knows', () => {
  it('a slow transfer: which way, how fast and over what', () => {
    expect(slowWords({ direction: 'out', name: 'Desk PC', rate: 12e6, link: 'wifi' })).toBe('Sending to Desk PC was slow: 12 MB/s over Wi-Fi.')
    expect(slowWords({ direction: 'in', name: 'Desk PC', rate: 1.5e6, link: 'ethernet' })).toBe('Receiving from Desk PC was slow: 1.5 MB/s over Ethernet.')
  })
  it('before a speed is known, no number is made up', () => {
    expect(slowWords({ direction: 'out', name: 'Desk PC', rate: 0, link: 'wifi' })).toBe('Sending to Desk PC was slow, over Wi-Fi.')
  })
  it('a transfer that stopped: the same reason as on the screen', () => {
    const failure = 'Desk PC ran out of space. Your files are still on this Mac.'
    expect(stoppedWords({ direction: 'out', name: 'Desk PC', failure })).toBe('Sending to Desk PC stopped. Desk PC ran out of space. Your files are still on this Mac.')
    expect(stoppedWords({ direction: 'in', name: 'Desk PC' })).toBe('Receiving from Desk PC stopped.')
  })
})

describe('the saved report', () => {
  it('is called by its name, wherever it is', () => {
    expect(fileName('/Users/sam/Downloads/Ithmo report 22 Dec.txt')).toBe('Ithmo report 22 Dec.txt')
    expect(fileName('C:\\Users\\sam\\Downloads\\Ithmo report 22 Dec (2).txt')).toBe('Ithmo report 22 Dec (2).txt')
  })
})
