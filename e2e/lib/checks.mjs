/* Runs the checks one after another. One that fails doesn't stop the walk, but fails the run at
   the end, unless it's a known fault: those are listed with their section of the brief, have to
   fail for the reason that's written there, and fail the run once they don't. */

export class Checks {
  results = []
  notes = []
  /** The check that's on */
  now = null

  /** `expected`: `{ check, section, says, why, on?: [systems], sometimes?: it depends on the moment, so it
      may pass, too }`; `failed(title)`: takes pictures */
  constructor({ expected = [], os = process.platform, print = console.log, failed = async () => {} } = {}) {
    this.expected = expected.filter((e) => !e.on || e.on.includes(os))
    this.print = print
    this.failed = failed
  }

  async check(title, fn) {
    const known = this.expected.find((e) => e.check === title)
    const began = Date.now()
    let why
    this.now = title
    try {
      await fn()
    } catch (e) {
      why = e.message
    }
    this.now = null
    const seconds = Math.round((Date.now() - began) / 100) / 10
    const is = why === undefined ? (known && !known.sometimes ? 'works now' : 'ok') : known?.says.test(why) ? 'expected' : 'failed'
    this.results.push({ title, is, seconds, ...(why && { why }), ...(known && { section: known.section }) })
    const mark = { ok: '✓', expected: '○', failed: '✗', 'works now': '✗' }[is]
    this.print(`${mark} ${title}${is === 'expected' ? ` — fails as expected (${known.section})` : is === 'works now' ? ` — works now (${known.section})` : ''}  ${seconds} s`)
    if (why) this.print(`    ${why.replaceAll('\n', '\n    ')}`)
    if (is === 'failed') await this.failed(title)
    return is === 'ok' || is === 'works now'
  }

  /** Worth knowing for whoever reads the report, and no fault of Ithmo's */
  note(what) {
    this.notes.push(what)
    this.print(`    (${what})`)
  }

  problems() {
    const ran = new Set(this.results.map((r) => r.title))
    return [
      ...this.results.filter((r) => r.is === 'failed').map((r) => `${r.title}: ${r.why}`),
      ...this.results.filter((r) => r.is === 'works now').map((r) => `${r.title} works now (${r.section}): take it off the list in e2e/expected.mjs`),
      ...this.expected.filter((e) => !ran.has(e.check)).map((e) => `“${e.check}” (${e.section}) is on the list in e2e/expected.mjs, but no such check ran`),
    ]
  }
}
