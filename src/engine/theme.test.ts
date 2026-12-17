/* Mission 09 §8.1: Settings → Appearance is System / Light / Dark, default
   System; with System the window follows the computer live. */
import { describe, expect, it } from 'vitest'
import { themeFor } from './theme'

describe('the window’s theme', () => {
  it('follows the computer with System', () => {
    expect(themeFor('system', 'dark')).toBe('dark')
    expect(themeFor('system', 'light')).toBe('light')
  })
  it('stays put with Light or Dark, whatever the computer does', () => {
    expect(themeFor('light', 'dark')).toBe('light')
    expect(themeFor('dark', 'light')).toBe('dark')
  })
  it('is System before the core has said', () => {
    expect(themeFor(undefined, 'dark')).toBe('dark')
  })
})
