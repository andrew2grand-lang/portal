import { describe, expect, it } from 'vitest'
import { dropLine } from './views'
import { doneTiming, etaWords, formatSpeed, ofTotal } from './format'

describe('speed and time left (the core decides; these only word them)', () => {
  it('speeds are always in MB/s, with a decimal under 10 (Mission 11 §3.5)', () => {
    expect(formatSpeed(4_500_000)).toBe('4.5 MB/s')
    expect(formatSpeed(8_000_000)).toBe('8.0 MB/s')
    expect(formatSpeed(10_000_000)).toBe('10 MB/s')
    expect(formatSpeed(45_000_000)).toBe('45 MB/s')
    expect(formatSpeed(120_000_000)).toBe('120 MB/s')
    expect(formatSpeed(900_000)).toBe('0.9 MB/s')
    expect(formatSpeed(1_100_000_000)).toBe('1100 MB/s')
  })
  it('time left as in the brief’s table: never a number of seconds, never half a minute', () => {
    expect(etaWords({ kind: 'unknown' })).toBe('')
    expect(etaWords({ kind: 'half_hours', n: 4 })).toBe('About 2 h left')
    expect(etaWords({ kind: 'half_hours', n: 5 })).toBe('About 2½ h left')
    expect(etaWords({ kind: 'minutes', n: 35 })).toBe('About 35 min left')
    expect(etaWords({ kind: 'minutes', n: 1 })).toBe('About 1 min left')
    expect(etaWords({ kind: 'under_a_minute' })).toBe('Less than a minute left')
    expect(etaWords({ kind: 'few_seconds' })).toBe('A few seconds left')
    expect(etaWords({ kind: 'finishing' })).toBe('Finishing…')
  })
  it('how much has arrived keeps the unit of the whole', () => {
    expect(ofTotal(368e6, 633e6)).toBe('368 of 633 MB')
    expect(ofTotal(1.2e9, 3.2e9)).toBe('1.2 of 3.2 GB')
    expect(ofTotal(331e6, 1.2e9)).toBe('0.3 of 1.2 GB')
    expect(ofTotal(0, 12e9)).toBe('0 of 12 GB')
    expect(ofTotal(1.25e6, 4.5e6)).toBe('1.3 of 4.5 MB')
    expect(ofTotal(999.7e6, 1e9)).toBe('1.0 of 1.0 GB')
    expect(ofTotal(12e3, 40e3)).toBe('12 of 40 KB')
    expect(ofTotal(5, 90)).toBe('5 of 90 B')
    // A file that grew since it was chosen: never more than all of it
    expect(ofTotal(640e6, 633e6)).toBe('633 of 633 MB')
  })
})

describe('the finished line (Review 04: the speed counts only what moved this time)', () => {
  it('says size, time and the average speed', () => {
    expect(doneTiming(633_000_000, 0, 7.4, 'sent')).toBe('633 MB in 7.4 s (86 MB/s)')
  })
  it('leaves bytes that were already there out of the speed', () => {
    expect(doneTiming(633_000_000, 280_000_000, 3, 'sent')).toBe('633 MB: 353 MB sent in 3.0 s (118 MB/s)')
    expect(doneTiming(633_000_000, 280_000_000, 3, 'arrived')).toBe('633 MB: 353 MB arrived in 3.0 s (118 MB/s)')
  })
  it('without a time, only the size', () => {
    expect(doneTiming(633_000_000, 0, undefined, 'sent')).toBe('633 MB')
  })
})


describe('the drop zone says where files go (beta.2)', () => {
  it('one computer, with how it is connected', () => {
    expect(dropLine([{ name: 'macbook one', link: 'wifi' }])).toBe('To macbook one · over Wi-Fi')
    expect(dropLine([{ name: 'Desk PC', link: 'ethernet' }])).toBe('To Desk PC · over Ethernet')
  })
  it('several: named, with the link only when they share it', () => {
    expect(dropLine([{ name: 'Desk PC', link: 'wifi' }, { name: 'MacBook Air', link: 'wifi' }])).toBe('To Desk PC and MacBook Air · over Wi-Fi')
    expect(dropLine([{ name: 'A', link: 'wifi' }, { name: 'B', link: 'ethernet' }])).toBe('To A and B')
    expect(dropLine(['A', 'B', 'C', 'D'].map((name) => ({ name, link: 'wifi' as const })))).toBe('To 4 computers · over Wi-Fi')
  })
  it('nowhere: nothing', () => {
    expect(dropLine([])).toBe('')
  })
})
