/* "Open at login" is unavailable in any build not made on GitHub's computers (CLAUDE.md, "This
   Mac: what to avoid"): the row is greyed out, says why, and is never shown on. */
import { renderToStaticMarkup } from 'react-dom/server'
import { describe, expect, it } from 'vitest'
import { NOT_IN_THIS_BUILD, OpenAtLoginRow, quietly } from './OpenAtLoginRow'

const html = (on: boolean, available: boolean) => renderToStaticMarkup(<OpenAtLoginRow on={on} available={available} onChange={() => {}} />)
const input = (h: string) => h.match(/<input[^>]*>/)?.[0] ?? ''

describe('the Open at login row', () => {
  it('says “Not available in this build”', () => {
    expect(NOT_IN_THIS_BUILD).toBe('Not available in this build')
  })

  it('in a build that can’t have a login item: greyed out, with the reason, and not on', () => {
    const h = html(false, false)
    expect(h).toContain(NOT_IN_THIS_BUILD)
    expect(h).toContain('data-disabled')
    expect(input(h)).toContain('disabled')
    expect(input(h)).not.toContain('checked')
  })

  it('says that it starts quietly, and where its icon is (Mission 12, item 45)', () => {
    expect(quietly('win')).toBe('Starts quietly beside the clock')
    expect(quietly('mac')).toBe('Starts quietly in the menu bar')
    expect(html(false, true)).toContain('Starts quietly')
    expect(html(false, false)).not.toContain('Starts quietly')
  })

  it('never shows it on without a login item to be on, even if something said it was', () => {
    expect(input(html(true, false))).not.toContain('checked')
  })

  it('in a build made on GitHub’s computers: a working switch, off or on as the system says', () => {
    const off = html(false, true)
    expect(off).not.toContain(NOT_IN_THIS_BUILD)
    expect(off).not.toContain('data-disabled')
    expect(input(off)).not.toContain('disabled')
    expect(input(off)).not.toContain('checked')
    expect(input(html(true, true))).toContain('checked')
  })
})
