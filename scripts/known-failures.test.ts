// The list of what the look checks may still find wrong, and its rules (Mission 11 §1, §15 step 2):
// a listed failure doesn't stop CI, a new one does, and so does a line on the list that is no
// longer true.
import { describe, expect, it } from 'vitest'
// @ts-expect-error: a plain .mjs script without types
import { KNOWN, ledger, partOf } from './known-failures.mjs'

interface Entry {
  check: string
  case: string | string[]
  what?: string
  when?: Record<string, string | string[]>
  why: string
  section: string
}

const LIST: Entry[] = [
  { check: 'frames', case: 'tip-replaced', what: 'two at once', why: 'two tips share a row', section: '§8.1' },
  { check: 'overlap', case: ['online', 'sending'], what: 'hole', when: { size: ['568×1061', '1920×1040'] }, why: 'the drop area stops at 320 px', section: '§9' },
  { check: 'ready-grid', case: 'the ring after → ', when: { engine: 'webkit' }, why: 'only :focus-visible', section: '§5.3' },
]

/** A run of one check against `LIST`: what it printed, and how many things fail it */
function trial(check: string, runs: [string, Record<string, string>, { what?: string; text: string }[]?][], cases?: string[]) {
  const lines: string[] = []
  const book = ledger(check, { known: LIST, cases, log: (l: string) => lines.push(l) })
  for (const [name, where, problems] of runs) book.run(name, where, problems)
  const failed: number = book.done()
  return { failed, said: lines.join('\n') }
}

describe('what the look checks may still find wrong', () => {
  it('a run with nothing wrong and nothing listed passes', () => {
    expect(trial('frames', [['tabs', { os: 'mac' }]], ['tabs', 'tip-replaced']).failed).toBe(0)
  })

  it('a failure that isn’t listed fails the run and says where and what', () => {
    const { failed, said } = trial('frames', [['tabs', { os: 'mac', size: '552×780' }, [{ what: 'moved', text: 'the title went from x 40 to 52' }]]], ['tabs', 'tip-replaced'])
    expect(failed).toBe(1)
    expect(said).toContain('✗ tabs · mac · 552×780')
    expect(said).toContain('moved: the title went from x 40 to 52')
  })

  it('a listed failure is said, with its reason and section, and doesn’t fail the run', () => {
    const { failed, said } = trial('frames', [['tip-replaced', { os: 'mac' }, [{ what: 'two at once', text: 'two notes for 310 ms' }]]])
    expect(failed).toBe(0)
    expect(said).toContain('tip-replaced')
    expect(said).toContain('two notes for 310 ms')
    expect(said).toContain('two tips share a row')
    expect(said).toContain('§8.1')
  })

  it('a listed case that passes fails the run: take it off the list', () => {
    const { failed, said } = trial('frames', [['tip-replaced', { os: 'mac' }], ['tip-replaced', { os: 'win' }]])
    expect(failed).toBe(1)
    expect(said).toMatch(/take it off the list/)
    expect(said).toContain('tip-replaced')
    expect(said).toContain('§8.1')
  })

  it('it is still true while any of the runs it speaks of fails', () => {
    const wrong = [{ what: 'two at once', text: 'two notes' }]
    expect(trial('frames', [['tip-replaced', { os: 'mac' }], ['tip-replaced', { os: 'win' }, wrong]]).failed).toBe(0)
  })

  it('a listed case hides nothing else that goes wrong in it', () => {
    const { failed, said } = trial('frames', [['tip-replaced', { os: 'mac' }, [{ what: 'two at once', text: 'two notes' }, { what: 'moved', text: 'the keys moved' }]]])
    expect(failed).toBe(1)
    expect(said).toContain('the keys moved')
  })

  it('a list of cases and sizes is one line each: the ones that pass come off', () => {
    const hole = [{ what: 'hole', text: '41 % empty' }]
    const { failed, said } = trial(
      'overlap',
      [
        ['online', { size: '568×1061' }, hole],
        ['online', { size: '1920×1040' }, hole],
        ['sending', { size: '568×1061' }, hole],
        ['sending', { size: '1920×1040' }],
      ],
      ['online', 'sending'],
    )
    expect(failed).toBe(1)
    expect(said).toMatch(/take it off the list.*sending.*1920×1040/)
    expect(said).not.toMatch(/take it off the list.*online/)
  })

  it('the same thing wrong at a size that isn’t listed fails the run', () => {
    const hole = [{ what: 'hole', text: '41 % empty' }]
    const { failed, said } = trial('overlap', [['online', { size: '568×1061' }, hole], ['online', { size: '1920×1040' }, hole], ['online', { size: '552×780' }, hole]], ['online', 'sending'])
    expect(failed).toBe(1)
    expect(said).toContain('✗ online · 552×780')
  })

  it('what wasn’t run is left alone: another engine, another part, --only', () => {
    expect(trial('ready-grid', [['the ring after → ', { engine: 'chromium' }]]).failed).toBe(0)
    expect(trial('overlap', [['online', { size: '552×780' }]], ['online', 'sending']).failed).toBe(0)
    expect(trial('ready-grid', [['the ring after → ', { engine: 'webkit' }]]).failed).toBe(1)
  })

  it('a line that names no case there is fails the run: it could never come off', () => {
    const { failed, said } = trial('frames', [['tabs', { os: 'mac' }]], ['tabs', 'tip-replaced-by-another'])
    expect(failed).toBe(1)
    expect(said).toMatch(/no such case.*tip-replaced/)
  })

  it('the real list: every line says what, why and which section fixes it, once', () => {
    const seen = new Set<string>()
    for (const k of KNOWN as Entry[]) {
      expect(['frames', 'overlap', 'ready-grid']).toContain(k.check)
      expect(k.why.length, JSON.stringify(k)).toBeGreaterThan(20)
      expect(k.section, JSON.stringify(k)).toMatch(/^§\d+(\.\d+)?$/)
      expect(Object.keys(k).filter((key) => !['check', 'case', 'what', 'when', 'why', 'section'].includes(key))).toEqual([])
      for (const name of [k.case].flat()) {
        const line = JSON.stringify([k.check, name, k.what, k.when])
        expect(seen.has(line), `twice on the list: ${line}`).toBe(false)
        seen.add(line)
      }
    }
  })
})

describe('--part', () => {
  const names = ['a', 'b', 'c', 'd', 'e', 'f', 'g']

  it('every case is in exactly one part, whole', () => {
    const parts = [1, 2, 3].map((n) => partOf(names, `${n}/3`) as string[])
    expect(parts.flat().sort()).toEqual(names)
    for (const p of parts) expect(p.length).toBeGreaterThanOrEqual(2)
  })

  it('without one, all of them; a part there isn’t is an error, never an empty run that passes', () => {
    expect(partOf(names, '')).toEqual(names)
    for (const bad of ['4/3', '0/3', 'x', '1/0', '1']) expect(() => partOf(names, bad)).toThrow(/--part/)
  })
})
