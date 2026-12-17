import { describe, expect, it } from 'vitest'
import { isLaptop, kindReasonLine, kindWords, statusWord, versionAdvice, waitingLine } from './deviceWords'

// The owner's Send review: one honest word per computer, the same in the
// device panel, the big header and Settings → Devices (the header said
// "Older version" while the chip said "Away" for the same computer)
describe('statusWord', () => {
  // Mission 09 §4: "Away" is "Asleep or off" everywhere
  it('says Connected, Asleep or off, Needs update', () => {
    expect(statusWord({ status: 'connected' })).toBe('Connected')
    expect(statusWord({ status: 'unreachable' })).toBe('Asleep or off')
    expect(statusWord({ status: 'incompatible', outdated: 'peer' })).toBe('Needs update')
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
    expect(versionAdvice(['MacBook Air'], 'peer')).toBe('MacBook Air needs an update to work with this one.')
    expect(versionAdvice(['MacBook Air', 'Desk PC'], 'peer')).toBe('MacBook Air and Desk PC need an update to work with this one.')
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
    expect(isLaptop(d({ name: 'Katie’s MacBook Air' }))).toBe(true)
    expect(isLaptop(d({ name: 'Studio iMac' }))).toBe(false)
    expect(isLaptop(d({ kind: 'pc', name: 'Andrey_ROG' }))).toBe(false)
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
  it('says who looks asleep, by number', () => {
    expect(waitingLine(['Desk PC'])).toBe('Desk PC looks asleep or off. Wake it and open Ithmo on it.')
    expect(waitingLine(['Desk PC', 'Studio'])).toBe('Both look asleep or off. Wake one and open Ithmo on it.')
    expect(waitingLine(['Desk PC', 'Studio', 'Air'])).toBe('They all look asleep or off. Wake one and open Ithmo on it.')
  })
})
