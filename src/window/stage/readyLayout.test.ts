/* Mission 10 §10: Ready to send is a grid, and today's list stays one setting
   away (READY_LAYOUT in src/brand.ts, docs/design/THEMES.md). Nobody may delete
   the list's components or unplug the switch without this saying so. */
import { readFileSync } from 'node:fs'
import { describe, expect, it } from 'vitest'

const idle = readFileSync('src/window/stage/Idle.tsx', 'utf8')
const brand = readFileSync('src/brand.ts', 'utf8')
const themes = readFileSync('docs/design/THEMES.md', 'utf8')
const css = readFileSync('src/window/stage/Stage.module.css', 'utf8')

describe('Ready to send: the grid, and the list one setting away', () => {
  it('one setting in src/brand.ts picks the layout, "grid" or "list"', () => {
    expect(brand).toMatch(/export const READY_LAYOUT: ReadyLayout = '(grid|list)'/)
    expect(brand).toMatch(/export type ReadyLayout = 'grid' \| 'list'/)
  })

  it('the browser preview can force either one with ?ready=, in development only', () => {
    expect(brand).toMatch(/get\('ready'\)/)
    expect(brand).toMatch(/import\.meta\.env\.DEV/)
  })

  it('the Send screen shows the list for "list" and the grid for "grid"', () => {
    expect(idle).toMatch(/readyLayout === 'list' \? <QueueView \/> : <ReadyGrid \/>/)
  })

  it('today’s list is still there: QueueView and its styles', () => {
    expect(idle).toMatch(/^function QueueView\(\)/m)
    for (const cls of ['.queueItems', '.queueItem', '.unqueue', '.addMore']) expect(css).toContain(cls)
  })

  it('THEMES.md says how to switch back', () => {
    expect(themes).toContain('Ready to send: switching back to the list')
    expect(themes).toContain('READY_LAYOUT')
    expect(themes).toContain('ready-list-0.6')
  })
})
