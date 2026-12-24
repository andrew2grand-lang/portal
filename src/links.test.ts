import { execFileSync } from 'node:child_process'
import { readFileSync } from 'node:fs'
import { describe, expect, it } from 'vitest'
import { LINKS, reportForm, websiteLink } from './links'

describe('links (Mission 04 §5)', () => {
  it('keeps the website in one place, not confirmed yet', () => {
    expect(LINKS.website).toBe('https://ithmo.com')
    expect(LINKS.confirmed).toBe(false)
  })
  it('opens nothing until confirmed', () => {
    expect(websiteLink(false)).toBeNull()
    expect(websiteLink(true)).toBe('https://ithmo.com')
  })
})

// Mission 11 §11.2. The owner: "people might completely spam if we just put an email address"
describe('where a report goes', () => {
  it('nowhere by itself: there’s no form yet, so it’s a file', () => {
    expect(LINKS.reportForm).toBe('')
    expect(reportForm()).toBeNull()
  })
  it('once the form is up, its address is all the app needs', () => {
    expect(reportForm('https://ithmo.com/report')).toBe('https://ithmo.com/report')
  })
  it('only ever a page of its own, over https', () => {
    for (const no of ['', ' ', 'http://ithmo.com/report', 'mailto:someone@example.com', 'ithmo.com/report', 'https://example.com/report', 'https://ithmo.com.example.com/report'])
      expect(reportForm(no), no).toBeNull()
  })
  it('no email address and no mail link anywhere in the app', () => {
    const files = execFileSync('git', ['ls-files', '-co', '--exclude-standard', 'src', 'src-tauri/src', 'src-tauri/capabilities', 'crates', 'index.html', 'accept.html'], { encoding: 'utf8' })
      .split('\n')
      // (tests have made-up ones, to see that they're hidden or turned down)
      .filter((f) => /\.(tsx?|css|html|rs|json)$/.test(f) && !/\.test\.tsx?$|\/tests\/|\/legacy\//.test(f))
    expect(files.length).toBeGreaterThan(100)
    const found = files.flatMap((f) => (readFileSync(f, 'utf8').match(/mailto:|[\w.+-]+@[\w-]+\.(?:com|net|org|app|io)\b/g) ?? []).map((m) => `${f}: ${m}`))
    expect(found).toEqual([])
  })
})
