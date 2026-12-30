import { describe, expect, it } from 'vitest'
import away from '../../src-tauri/tests/fixtures/away.json'
import type { Away, Peer } from '../engine/types'
import { isLaptop, kindReasonLine, kindWords, statusSentence, statusSentences, statusWord, versionAdvice, waitingLine } from './deviceWords'

// The owner's Send review: one honest word per computer, the same in the
// device panel, the big header and Settings → Devices (the header said
// "Older version" while the chip said "Away" for the same computer)
describe('statusWord', () => {
  it('says Connected, Needs update', () => {
    expect(statusWord({ status: 'connected' })).toBe('Connected')
    expect(statusWord({ status: 'incompatible', outdated: 'peer' })).toBe('Needs update')
  })

  // Mission 12 §12 (it was "Asleep or off" for all of them, Mission 09 §4): "this is not good because
  // it's not true". Only what's known; asleep and closed there it has said itself
  it('says why one isn’t there in four words, the menu’s own (tray.rs reads the same file)', () => {
    expect(away.map((r) => r.why)).toEqual(['asleep', 'closed', 'other_network', 'disconnected', 'not_found', 'offline'])
    for (const { why, word, sentence } of away) {
      const peer = { name: 'Desk PC', status: 'unreachable', why: why as Away, here: why === 'offline' ? 'this Mac' : undefined } as const
      expect(statusWord(peer)).toBe(word)
      expect(statusSentence(peer)).toBe(sentence)
    }
    expect(statusWord({ status: 'unreachable' }), 'nothing is known').toBe('Not found')
  })

  it('says it of several at once, each only of those it’s true for', () => {
    const p = (name: string, why?: Away) => ({ name, status: 'unreachable' as const, why })
    expect(statusSentences([p('A', 'asleep'), p('B', 'asleep')])).toBe('A and B are asleep')
    expect(statusSentences([p('A', 'closed'), p('B', 'closed')])).toBe('Ithmo is closed on A and B')
    expect(statusSentences([p('A', 'other_network'), p('B', 'other_network')])).toBe('A and B are on another network')
    expect(statusSentences([p('A'), p('B', 'not_found')])).toBe('A and B weren’t found')
    expect(statusSentences([p('A', 'asleep'), p('B', 'not_found')])).toBe('A is asleep')
    // (it's this computer that is: no other's name in it)
    expect(statusSentences([p('A', 'offline'), p('B', 'offline')].map((x) => ({ ...x, here: 'this PC' })))).toBe('This PC is offline')
  })

  // The owner's bug: the Air (beta.1) said "My MacBook Neo: older version"
  // about the newer computer. "Needs update" only on the side whose partner
  // is behind; the side behind says to update itself.
  it('never calls the newer computer the one that needs updating', () => {
    expect(statusWord({ status: 'incompatible', outdated: 'self' })).toBe('Update this computer')
    expect(statusWord({ status: 'incompatible', outdated: 'peer' })).toBe('Needs update')
  })

  it('says on each side which computer to update (Mission 09 §9.2’s words)', () => {
    expect(versionAdvice(['My MacBook Neo'], 'self')).toBe('Update this computer to use Ithmo with My MacBook Neo.')
    expect(versionAdvice(['MacBook Air'], 'peer')).toBe('Update Ithmo on MacBook Air: Settings, then Check for updates.')
    expect(versionAdvice(['MacBook Air', 'Desk PC'], 'peer')).toBe('Update Ithmo on MacBook Air and Desk PC: Settings, then Check for updates.')
    expect(versionAdvice(['MacBook Air', 'Desk PC'], 'self')).toBe('Update this computer to use Ithmo with MacBook Air and Desk PC.')
  })

  it('blames neither when both run the same version and still can’t talk', () => {
    expect(versionAdvice(['Desk PC'], 'neither')).toBe('Desk PC isn’t compatible with this version.')
    expect(versionAdvice(['Desk PC', 'Studio'], 'neither')).toBe('Desk PC and Studio aren’t compatible with this version.')
    expect(statusWord({ status: 'incompatible', outdated: 'neither' })).toBe('Not compatible')
  })

  it('says what is true while it lasts', () => {
    expect(statusWord({ status: 'connecting' })).toBe('Connecting…')
    expect(statusWord({ status: 'disconnected' })).toBe('Disconnected')
  })
})

// Mission 09 §2.3: the icon follows what the computer says it is
describe('laptop or desktop icon', () => {
  type D = Parameters<typeof isLaptop>[0]
  const d = (over: Partial<D>): D => ({ kind: 'mac', name: 'Studio', ...over })
  it('goes by the computer’s own word first', () => {
    expect(isLaptop(d({ form: 'desktop', name: 'MacBook Air' }))).toBe(false)
    expect(isLaptop(d({ form: 'laptop', kind: 'pc', name: 'Desk PC' }))).toBe(true)
  })
  it('without it (an older version), guesses from the name, then the system, as before', () => {
    expect(isLaptop(d({ name: 'Robin’s MacBook Air' }))).toBe(true)
    expect(isLaptop(d({ name: 'Studio iMac' }))).toBe(false)
    expect(isLaptop(d({ kind: 'pc', name: 'Robin1_ROG' }))).toBe(false)
    expect(isLaptop(d({ kind: 'mac', name: 'Work' }))).toBe(true)
  })
})

describe('a computer’s kind in words (the pairing list, ref 05)', () => {
  it('says the system and the kind', () => {
    expect(kindWords({ kind: 'pc', os: 'Windows', form: 'desktop' })).toBe('Windows desktop')
    expect(kindWords({ kind: 'mac', os: 'macOS', form: 'laptop' })).toBe('Mac laptop')
  })
  it('says the system alone when the computer didn’t say (an older version)', () => {
    expect(kindWords({ kind: 'mac', os: 'macOS' })).toBe('macOS')
  })
})

// Mission 09 §2.2: the Change sheet says why Ithmo picked what it did
describe('why this computer shows as a laptop or a desktop', () => {
  it('names the evidence, on a Mac and on Windows', () => {
    expect(kindReasonLine('battery', 'laptop', 'mac')).toBe('Ithmo picked Laptop because this Mac has a battery.')
    expect(kindReasonLine('no_battery', 'desktop', 'mac')).toBe('Ithmo picked Desktop because this Mac has no battery.')
    expect(kindReasonLine('chassis_laptop', 'laptop', 'win')).toBe('Ithmo picked Laptop because Windows says this PC is a laptop.')
    expect(kindReasonLine('chassis_desktop', 'desktop', 'win')).toBe('Ithmo picked Desktop because Windows says this PC is a desktop.')
    expect(kindReasonLine('battery', 'laptop', 'win')).toBe('Ithmo picked Laptop because this PC has a battery.')
  })
  it('owns up to a guess, and to the person’s own pick', () => {
    expect(kindReasonLine('guessed', 'laptop', 'mac')).toBe('Ithmo couldn’t tell, so it guessed.')
    expect(kindReasonLine('picked', 'desktop', 'mac')).toBe('You picked this.')
  })
})

// Mission 09 §4: nobody reachable, a card instead of a grey sentence
describe('waiting for your computers', () => {
  const gone = (...whys: Away[]) => whys.map((why, i) => ({ name: ['Desk PC', 'Studio iMac', 'Old Laptop'][i], status: 'unreachable', why }) as Pick<Peer, 'name' | 'status' | 'why'>)
  it('says why it isn’t there, and what to do about it', () => {
    expect(waitingLine(gone('not_found'))).toBe('Desk PC wasn’t found. It may be off, asleep or on another Wi-Fi.')
    expect(waitingLine(gone('asleep'))).toBe('Desk PC is asleep. Wake it, and it connects by itself.')
    expect(waitingLine(gone('closed'))).toBe('Ithmo is closed on Desk PC. Open it there, and it connects by itself.')
    expect(waitingLine(gone('other_network'))).toBe('Desk PC is on another network. Put both on the same network. Some guest Wi-Fis keep devices apart.')
    expect(waitingLine(gone('disconnected'))).toBe('Desk PC disconnected from this computer. Press Connect there.')
  })
  it('says it of two and of more', () => {
    expect(waitingLine(gone('not_found', 'not_found'))).toBe('Neither was found. They may be off, asleep or on another Wi-Fi.')
    expect(waitingLine(gone('asleep', 'asleep', 'asleep'))).toBe('They’re all asleep. Wake one, and it connects by itself.')
    expect(waitingLine(gone('other_network', 'other_network'))).toBe('Both are on another network. Put all three on the same network. Some guest Wi-Fis keep devices apart.')
    // The menu beside the clock says the same first sentence (`tray.rs`)
    for (const r of away.filter((r) => r.why !== 'offline')) {
      expect(waitingLine(gone(r.why as Away, r.why as Away)).startsWith(`${r.both}. `), r.both).toBe(true)
      expect(waitingLine(gone(r.why as Away, r.why as Away, r.why as Away)).startsWith(`${r.all}. `), r.all).toBe(true)
    }
    expect(waitingLine(gone('closed', 'not_found'))).toBe('Ithmo is closed on Desk PC, and Studio iMac wasn’t found.')
    expect(waitingLine(gone('closed', 'not_found', 'asleep'))).toBe('None of them is there right now. Wake one and open Ithmo on it.')
  })
  it('says of itself that it has no network, not of the others that they may be asleep', () => {
    const here = (n: number) => gone(...Array<Away>(n).fill('offline')).map((p) => ({ ...p, here: 'this Mac' }))
    expect(waitingLine(here(1))).toBe('This Mac is offline. Desk PC connects by itself when the network is back.')
    for (const n of [2, 3]) expect(waitingLine(here(n))).toBe('This Mac is offline. They connect by themselves when the network is back.')
    const { both, all } = away.find((r) => r.why === 'offline')!
    expect([both, all]).toEqual(['This Mac is offline', 'This Mac is offline'])
  })
  it('never says asleep or closed of one that hasn’t said so', () => {
    for (const why of ['not_found', 'other_network'] as const) {
      for (const n of [1, 2, 3]) expect(waitingLine(gone(...Array<Away>(n).fill(why)))).not.toMatch(/(is|are|all) asleep|closed/)
    }
  })
})
