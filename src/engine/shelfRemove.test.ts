/* Mission 10 §5: the Shelf's × is a double press. The first press turns it into a
   red "Remove" (no question mark: the owner found "Remove?" "just weird"); the
   second removes. Pressing anywhere else, Esc, or about 3 s turns it back into ×.
   Nothing in the list changes size, before or after. */
import { describe, expect, it } from 'vitest'
import { REMOVE_ARMED_MS, removeStep } from './shelfRemove'

describe('the Shelf × is a double press', () => {
  it('the first press arms it and removes nothing', () => {
    expect(removeStep('idle', 'press')).toEqual({ state: 'armed', remove: false })
  })
  it('the second press removes it', () => {
    expect(removeStep('armed', 'press')).toEqual({ state: 'idle', remove: true })
  })
  it('pressing anywhere else, Esc, or the time running out puts the × back and removes nothing', () => {
    for (const event of ['elsewhere', 'escape', 'timeout'] as const) {
      expect(removeStep('armed', event), event).toEqual({ state: 'idle', remove: false })
    }
  })
  it('those do nothing to a ×  that was never pressed', () => {
    for (const event of ['elsewhere', 'escape', 'timeout'] as const) {
      expect(removeStep('idle', event), event).toEqual({ state: 'idle', remove: false })
    }
  })
  it('stays armed for about 3 seconds', () => {
    expect(REMOVE_ARMED_MS).toBe(3000)
  })
})
