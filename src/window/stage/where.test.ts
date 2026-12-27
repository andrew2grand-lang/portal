import { describe, expect, it } from 'vitest'
import { goTo } from './where'

describe('where files go, in words (Mission 12 §16)', () => {
  it('is the folder only, from the person’s own one on', () => {
    expect(goTo('/Users/sam/Downloads', 'mac')).toBe('Downloads')
    expect(goTo('/Users/sam/Downloads/Ithmo', 'mac')).toBe('Downloads/Ithmo')
    expect(goTo('/Users/sam/Desktop/New arrivals', 'mac')).toBe('Desktop/New arrivals')
    expect(goTo('/Users/sam/Documents/Work/2027/From the PC', 'mac')).toBe('2027/From the PC')
    expect(goTo('/Volumes/Stick/Received', 'mac')).toBe('Stick/Received')
    expect(goTo('C:\\Users\\Sam\\Downloads', 'win')).toBe('Downloads')
    expect(goTo('C:\\Users\\Sam\\Desktop\\New arrivals', 'win')).toBe('Desktop\\New arrivals')
    expect(goTo('D:\\Incoming', 'win')).toBe('D:\\Incoming')
  })
  it('a person’s own folder itself is called by its name', () => {
    expect(goTo('/Users/sam', 'mac')).toBe('Users/sam')
    expect(goTo(undefined, 'mac')).toBe('Downloads')
  })
})
