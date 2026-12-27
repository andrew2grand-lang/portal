/* "Waiting for your computers" (Mission 12, item 1; ref 08): three rings in every form of the card, never one, whatever
   its height. On screen, at every size: scripts/tile-rings.mjs. */
import { describe, expect, it } from 'vitest'
import { formFor } from './WaitingCard'

describe('the waiting card', () => {
  it('with enough room the large form in the middle, else the rings beside the words, smaller on a very low card', () => {
    expect([700, 264].map(formFor)).toEqual(['full', 'full'])
    expect([263, 180].map(formFor)).toEqual(['low', 'low'])
    expect([179, 90, 0].map(formFor)).toEqual(['lowest', 'lowest', 'lowest'])
  })
})
