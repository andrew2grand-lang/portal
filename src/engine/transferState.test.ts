import { describe, expect, it } from 'vitest'
import states from '../../src-tauri/tests/fixtures/states.json'
import { shorter, transferState } from './transferState'
import type { Shown } from './transferState'

const SHOWN: Shown[] = ['moving', 'waiting', 'reconnecting', 'looking', 'asleep', 'closed', 'other_network', 'offline', 'paused_here', 'paused_there', 'paused_both', 'asks']
type T = Parameters<typeof transferState>[0]
const t = (over: Partial<T>): T => ({ direction: 'out', phase: 'transfer', shown: 'moving', linkAtEnd: 'wifi', ...over }) as T
const to = (over: Partial<T>) => transferState(t(over), 'Desk PC', 'this Mac')
const words = (over: Partial<T>) => {
  const s = to(over)
  return [s.title, s.line ?? '', s.numbers, s.tile.word, s.row.title, s.row.numbers, s.group].join(' | ')
}

// Mission 11 §2.8, the brief's own table
describe('what a transfer shows', () => {
  it.each([
    [t({}), 'Sending to Desk PC', undefined, 'moving', 'pause', 'Sending', 'active'],
    [t({ direction: 'in' }), 'Receiving from Desk PC', undefined, 'moving', 'pause', 'Receiving', 'active'],
    [t({ shown: 'waiting' }), 'Sending to Desk PC', 'Waiting for Desk PC…', 'slow', 'pause', 'Sending', 'active'],
    [t({ shown: 'reconnecting' }), 'Sending to Desk PC', 'Connection lost. Reconnecting…', 'slow', 'pause', 'Reconnecting', 'warn'],
    [t({ shown: 'reconnecting', trying: true }), 'Sending to Desk PC', 'Trying to reach Desk PC…', 'slow', 'pause', 'Reconnecting', 'warn'],
    [t({ shown: 'looking' }), 'Sending to Desk PC', 'Desk PC can’t be reached. It carries on by itself when it’s back.', 'still', 'pause', 'Not found', 'off'],
    [t({ shown: 'asleep' }), 'Sending to Desk PC', 'Desk PC is asleep. It carries on by itself when it’s back.', 'still', 'pause', 'Asleep', 'off'],
    [t({ shown: 'closed' }), 'Sending to Desk PC', 'Ithmo is closed there. It carries on by itself when it’s back.', 'still', 'pause', 'Ithmo is closed there', 'off'],
    [t({ shown: 'other_network' }), 'Sending to Desk PC', 'Desk PC is on another network. Put both on the same one, and it carries on by itself.', 'still', 'pause', 'On another network', 'off'],
    [t({ shown: 'offline' }), 'Sending to Desk PC', 'This Mac is offline. It carries on when the Wi-Fi is back.', 'still', 'pause', 'This Mac is offline', 'off'],
    [t({ shown: 'paused_here' }), 'Paused', 'Sending to Desk PC. What’s done is kept for 24 hours, then deleted.', 'paused', 'resume', 'Paused', 'warn'],
    [t({ shown: 'paused_here', direction: 'in' }), 'Paused', 'Receiving from Desk PC. What’s done is kept for 24 hours, then deleted.', 'paused', 'resume', 'Paused', 'warn'],
    [t({ shown: 'paused_there' }), 'Paused by Desk PC', 'Only Desk PC can resume it. What’s done is kept for 24 hours, then deleted.', 'paused', undefined, 'Paused', 'warn'],
    [t({ shown: 'paused_both' }), 'Paused here and on Desk PC', 'It goes on once both resume. What’s done is kept for 24 hours, then deleted.', 'paused', 'resume', 'Paused', 'warn'],
    [t({ shown: 'asks', asks: { why: 'twice' } }), 'Sending to Desk PC', 'Ithmo closed unexpectedly twice at this point, so it waits for you.', 'still', 'continue', 'Waiting for you', 'warn'],
  ] as const)('%#: %o', (facts, title, line, orb, key, word, presence) => {
    const s = transferState(facts, 'Desk PC', 'this Mac')
    expect([s.title, s.line, s.orb, s.key, s.tile.word, s.tile.presence]).toEqual([title, line, orb, key, word, presence])
  })

  it('speaks of a network where the two are on a cable, not of Wi-Fi', () => {
    expect(to({ shown: 'offline', linkAtEnd: 'ethernet' }).line).toBe('This Mac is offline. It carries on when the network is back.')
  })

  it('says “paused” only when a person pressed Pause, and always then', () => {
    for (const direction of ['out', 'in'] as const) {
      for (const shown of SHOWN) {
        const said = words({ shown, direction, asks: { why: 'twice' } })
        expect(/paused/i.test(said), `${shown}: ${said}`).toBe(shown.startsWith('paused'))
      }
    }
  })

  it('has Pause whenever nobody has paused it: a drop never takes a key away', () => {
    for (const shown of ['moving', 'waiting', 'reconnecting', 'looking', 'asleep', 'closed', 'offline'] as const) expect(to({ shown }).key, shown).toBe('pause')
  })

  // Mission 12 §5: his wish; Mission 11 had taken "Try now" out
  it('has “Try again now” wherever the other computer doesn’t answer, and nowhere else', () => {
    expect(SHOWN.filter((shown) => to({ shown, asks: { why: 'twice' } }).again)).toEqual(['reconnecting', 'looking', 'asleep', 'closed', 'other_network'])
    expect(to({ phase: 'offer', shown: undefined, unanswered: true }).again).toBeFalsy()
  })

  // The orb turned for a minute and a half for an app that was closed there
  it('rests the orb once nobody has answered for a while, and at once after a goodbye', () => {
    expect(SHOWN.filter((shown) => to({ shown, asks: { why: 'twice' } }).orb === 'still')).toEqual(['looking', 'asleep', 'closed', 'other_network', 'offline', 'asks'])
  })

  it('keeps the title through every state but a person’s pause: only the line under it changes', () => {
    for (const shown of ['moving', 'waiting', 'reconnecting', 'looking', 'asleep', 'closed', 'offline', 'asks'] as const) {
      expect(to({ shown, asks: { why: 'twice' } }).title, shown).toBe('Sending to Desk PC')
    }
  })

  it('lets the edge light travel only while something moves', () => {
    expect(SHOWN.filter((shown) => to({ shown }).light)).toEqual(['moving'])
  })

  // The other computer asks the person there (§2.7)
  it('says that somebody has to look at it there', () => {
    expect(to({ shown: 'waiting', waitingThere: true }).line).toBe('Waiting for Desk PC: somebody has to look at it there.')
  })

  // Mission 11 §13.7: whose cloud it is doesn't matter
  it('says which file has to come from the cloud first', () => {
    const s = to({ shown: 'waiting', cloud: 'IMG_2042.jpg' })
    expect([s.title, s.line, s.row.numbers, s.key]).toEqual(['Sending to Desk PC', 'Downloading “IMG_2042.jpg” from the cloud first.', 'from the cloud first', 'pause'])
    expect(to({ shown: 'moving', cloud: 'IMG_2042.jpg' }).line).toBeUndefined()
  })

  // Mission 12 §36: all of them first, then the send
  const cloud = (over: object = {}) => ({ place: 'icloud', files: 3, of: 27, bytes: 6_500_000, total: 58_800_000, added: false, over: false, ...over }) as NonNullable<T['fromCloud']>
  it('downloads first, and only Cancel is there meanwhile', () => {
    const s = to({ fromCloud: cloud() })
    expect([s.title, s.line, s.dot, s.key, s.numbers, s.orb, s.light, s.tile.word]).toEqual([
      'Downloading from iCloud', 'First onto this Mac, then to Desk PC by itself.', undefined, undefined, '', 'moving', false, 'Waiting for iCloud',
    ])
    expect([s.row.title, s.row.numbers]).toEqual(['Downloading for Desk PC', 'from iCloud first'])
    expect(to({ fromCloud: cloud({ place: 'other' }) }).title).toBe('Downloading from the cloud')
  })
  it('the tile is the other computer’s, and it doesn’t download anything', () => {
    expect(to({ fromCloud: cloud({ place: 'one_drive' }) }).tile.word).toBe('Waiting for OneDrive')
    expect(to({ fromCloud: cloud({ place: 'other' }) }).tile.word).toBe('Waiting for the cloud')
  })
  it('that takes long says so, and offers the rest if there is one; nothing is given up by itself', () => {
    const s = to({ fromCloud: cloud({ slow: true, rest: 5 }) })
    expect([s.title, s.line, s.key]).toEqual(['Downloading from iCloud', 'iCloud is taking its time.', 'rest'])
    expect(to({ fromCloud: cloud({ slow: true, rest: 0 }) }).key).toBeUndefined()
    expect(to({ fromCloud: cloud({ slow: true, place: 'other' }) }).line).toBe('The cloud is taking its time.')
    expect(to({ fromCloud: cloud({ slow: true, added: true, of: 5 }) }).line).toBe('iCloud is taking its time.')
  })
  it('the other computer says why nothing comes yet', () => {
    const s = to({ direction: 'in', fromCloud: cloud() })
    expect([s.title, s.line, s.dot, s.key, s.numbers, s.light]).toEqual(['Receiving from Desk PC', 'It’s getting the files from iCloud first. They come by themselves.', undefined, undefined, '', false])
    expect(s.row.numbers).toBe('from iCloud first')
  })
  it('a lost connection is still said, and the title stays', () => {
    const s = to({ phase: 'paused', shown: 'reconnecting', fromCloud: cloud() })
    expect([s.title, s.line, s.tile.word]).toEqual(['Downloading from iCloud', 'Connection lost. Reconnecting…', 'Reconnecting'])
  })
  it('once they’re here it’s a send like any other', () => {
    expect(to({ fromCloud: cloud({ over: true, files: 27 }) })).toEqual(to({}))
  })
  it('added ones say so on the send that’s under way', () => {
    const s = to({ fromCloud: cloud({ added: true, of: 5 }) })
    expect([s.title, s.line, s.numbers, s.key]).toEqual(['Sending to Desk PC', 'The added files come from iCloud first.', '3 of 5 files', 'pause'])
    expect(to({ direction: 'in', fromCloud: cloud({ added: true, of: 5 }) }).line).toBe('The added files come from iCloud first.')
  })

  // Mission 11 §3.1
  it('is the same screen while it’s offered; that it waits for an answer comes after a second', () => {
    const asked = to({ phase: 'offer', shown: undefined })
    expect([asked.title, asked.line, asked.tile.word]).toEqual(['Sending to Desk PC', undefined, 'Sending'])
    const waits = to({ phase: 'offer', shown: undefined, unanswered: true })
    expect([waits.title, waits.line, waits.tile.word, waits.key]).toEqual(['Sending to Desk PC', 'Waiting for Desk PC to accept', 'Asked to accept', undefined])
    expect(waits.row.title).toBe('Waiting for Desk PC to accept')
  })
})

/* The menu says the same (`tray.rs` reads this file in its own test): its
   line for a state, beside the word on the computer's tile. */
describe('the menu’s words', () => {
  it('stand beside the tile’s for every state, both ways', () => {
    expect(states.map((r) => `${r.shown} ${r.direction}`)).toEqual(SHOWN.flatMap((x) => [`${x} out`, `${x} in`]))
    for (const row of states) {
      const s = to({ shown: row.shown as Shown, direction: row.direction as 'in' | 'out', asks: { why: 'twice' } })
      expect(s.tile.word, `${row.shown} ${row.direction}`).toBe(row.tile)
      expect(/paused/i.test(row.menu), row.menu).toBe(row.shown.startsWith('paused'))
    }
  })
})

// Mission 12 §12, the review of the whole: "Ithmo is clos…" on a tile. That each one fits is overlap.mjs's (`tiles-…`)
describe('the shorter words for a narrow tile', () => {
  it('say the same, and are shorter', () => {
    expect(
      ['Ithmo is closed there', 'On another network', 'This Mac is offline', 'This PC is offline', 'Wants to send', 'Waiting for you', 'Waiting for iCloud', 'Asked to accept', 'Update this computer', 'Not compatible', 'Removed this computer'].map(shorter),
    ).toEqual(['Closed there', 'Other network', 'Offline here', 'Offline here', 'Asks you', 'Needs you', 'Waiting', 'Asked', 'Update here', 'Incompatible', 'Removed'])
  })
  it('the others are short enough as they are', () => {
    for (const word of ['Connected', 'Connecting…', 'Asleep', 'Not found', 'Disconnected', 'Reconnecting', 'Needs update', 'Sending', 'Paused']) expect(shorter(word)).toBe(word)
  })
})
