/* The "Report a problem" sheet (Mission 11 §11.2, ref 09), as it's drawn. What it does with the
   keyboard, and that nothing under it moves, is in scripts/frames.mjs. */
import { renderToStaticMarkup } from 'react-dom/server'
import { describe, expect, it } from 'vitest'
import { ReportCard } from './ReportSheet'

const nothing = () => {}
const html = (report: Partial<Parameters<typeof ReportCard>[0]['report']> = {}, more: { side?: 'mac' | 'win'; form?: string | null } = {}) =>
  renderToStaticMarkup(<ReportCard side={more.side ?? 'mac'} form={more.form ?? null} report={{ about: '', ...report }} onClose={nothing} onSave={nothing} onShow={nothing} />)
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
  it('when it couldn’t be saved, says so there, and what was typed stays', () => {
    const h = html({ about: 'It stopped.', error: 'Couldn’t save the report. Try again.' })
    expect(h).toMatch(/role="alert"[^>]*>Couldn’t save the report\. Try again\.</)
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
