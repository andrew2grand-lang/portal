/* The "Report a problem" sheet (Mission 11 §11.2, ref 09), as it's drawn. What it does with the
   keyboard, and that nothing under it moves, is in scripts/frames.mjs. */
import { renderToStaticMarkup } from 'react-dom/server'
import { describe, expect, it } from 'vitest'
import { ReportCard } from './ReportSheet'

const nothing = () => {}
const html = (report: Partial<Parameters<typeof ReportCard>[0]['report']> = {}, more: { side?: 'mac' | 'win'; form?: string | null } = {}) =>
  renderToStaticMarkup(<ReportCard side={more.side ?? 'mac'} form={more.form ?? null} report={{ about: '', hide: '', words: report.about ?? '', ...report }} onClose={nothing} onSave={nothing} onShow={nothing} />)
const words = (h: string) => h.replace(/<[^>]+>/g, '|').replace(/\|+/g, '|')

describe('writing a report', () => {
  it('says what it is, asks what happened, and has what Ithmo knows in the box', () => {
    const h = html({ about: 'Sending to Desk PC was slow: 12 MB/s over Wi-Fi.' })
    expect(words(h)).toContain('|Report a problem|')
    expect(h).toMatch(/<label[^>]*for="([^"]+)"[^>]*>What happened\?<\/label>/)
    expect(h).toMatch(/<textarea[^>]*>\n?Sending to Desk PC was slow: 12 MB\/s over Wi-Fi\.<\/textarea>/)
  })
  it('adds the technical log unless it’s switched off, and says that names are hidden in it', () => {
    const h = html()
    expect(words(h)).toContain('|Add the technical log|Names, addresses and file names are hidden.|')
    expect(h.match(/<input[^>]*role="switch"[^>]*>/)?.[0]).toContain('checked')
  })
  it('is a dialog with a name, Cancel, × and Save report', () => {
    const h = html()
    expect(h).toMatch(/role="dialog"[^>]*aria-modal="true"/)
    expect(h).toContain('aria-label="Close"')
    expect(words(h)).toContain('|Cancel|Save report|')
    expect(words(h)).not.toContain('Send report')
  })
  it('with a form to send it to, the key says so', () => {
    const h = html({}, { form: 'https://ithmo.com/report' })
    expect(words(h)).toContain('|Send report|')
    expect(words(h)).not.toContain('Save report')
  })
  it('opens with what was typed the last time, too', () => {
    expect(html({ about: 'It was slow.', words: 'It was slow. Since today.' })).toMatch(/It was slow\. Since today\.<\/textarea>/)
  })
  it('while it saves, the key says so and nothing more can be typed: it wouldn’t be in the report', () => {
    const h = html({ saving: true })
    expect(words(h)).toContain('|Saving…|')
    expect(words(h)).not.toContain('Save report')
    expect(h).toMatch(/<textarea[^>]*readOnly/i)
    const key = h.match(/<button[^>]*aria-busy="true"[^>]*>/)?.[0]
    expect(key).toBeTruthy()
    // (greyed out it would lose the keyboard)
    expect(key).not.toMatch(/disabled/)
    expect(html()).not.toMatch(/aria-busy="true"|readOnly/i)
  })
  it('says when no more fits, instead of cutting it off without a word', () => {
    expect(words(html({ words: 'x'.repeat(4000) }))).toContain('|That’s as much as fits.|')
    expect(words(html({ words: 'x'.repeat(3999) }))).not.toContain('as much as fits')
  })
  it('when it couldn’t be saved, says so there', () => {
    const h = html({ about: 'It stopped.', error: 'The report wasn’t saved. There’s no room left on this disk.' })
    expect(h).toMatch(/role="alert"[^>]*>The report wasn’t saved\. There’s no room left on this disk\.</)
    expect(h).toMatch(/It stopped\.<\/textarea>/)
  })
})

describe('once it’s saved', () => {
  const path = '/Users/sam/Downloads/Ithmo report 22 Dec.txt'
  it('says where it is and what to do with it', () => {
    const h = words(html({ path }))
    expect(h).toContain('|Report saved|')
    expect(h).toContain('“Ithmo report 22 Dec.txt” is in Downloads. Send it to whoever gave you Ithmo.')
    expect(h).toContain('|Done|Show in Finder|')
    expect(h).not.toContain('What happened?')
  })
  it('on Windows it’s File Explorer', () => {
    expect(words(html({ path: 'C:\\Users\\sam\\Downloads\\Ithmo report 22 Dec.txt' }, { side: 'win' }))).toMatch(/“Ithmo report 22 Dec\.txt”.*\|Show in File Explorer\|/)
  })
  it('with a form, it goes in there', () => {
    const h = words(html({ path }, { form: 'https://ithmo.com/report' }))
    expect(h).toContain('“Ithmo report 22 Dec.txt” is in Downloads. Add it to the page that just opened.')
    expect(h).not.toContain('whoever')
  })
})
