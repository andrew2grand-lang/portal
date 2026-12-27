// The checks that look at the window run in CI, whole, in every engine (Mission 11 §1). The grid's
// keyboard test existed when the ring was missing on every Mac; no CI ran it. A part that no job
// runs, or a check in one engine only, would be the same again, and as quiet.
import { existsSync, readFileSync } from 'node:fs'
import { describe, expect, it } from 'vitest'

const yml = readFileSync('.github/workflows/ui.yml', 'utf8').replace(/\r\n/g, '\n')
const list = (text: string | undefined) => (text ?? '').split(',').map((s) => s.trim()).filter(Boolean)

/** Every job: its name in the file, where it runs, when, its parts, and what it runs */
const jobs = yml
  .slice(yml.indexOf('\njobs:\n') + 7)
  .split(/^ {2}(?=[a-z][a-z0-9-]*:\n)/m)
  .filter((text) => /^[a-z]/.test(text))
  .map((text) => ({
    id: text.slice(0, text.indexOf(':')),
    text,
    on: /runs-on: (.+)/.exec(text)?.[1] ?? '',
    when: /^ {4}if: (.+)/m.exec(text)?.[1] ?? '',
    parts: list(/^ {8}part: \[(.+)\]/m.exec(text)?.[1]),
    runs: [...text.matchAll(/run: (node .+)/g)].map((m) => m[1]),
  }))
const byHand = (job: (typeof jobs)[number]) => job.when.includes("'sheets'") && !job.when.includes('push')
const onPush = jobs.filter((job) => !byHand(job))
/** Every way a check is run on a push to main: [engine, job] */
const engines = (script: string) =>
  onPush.flatMap((job) => job.runs.filter((r) => r.includes(`scripts/${script}`)).map((r) => /--engine=(\w+)/.exec(r)?.[1] ?? 'chromium'))

describe('the look checks run in CI', () => {
  it('reads the workflow (so that the rest of this file means something)', () => {
    expect(jobs.length).toBeGreaterThan(5)
    expect(jobs.every((job) => job.on && job.text.includes('steps:'))).toBe(true)
  })

  it('one thing at a time, on every frame, and the grid’s keys: in Chromium, Edge and WebKit', () => {
    for (const script of ['frames.mjs', 'ready-grid.mjs']) expect(new Set(engines(script)), script).toEqual(new Set(['chromium', 'msedge', 'webkit']))
  })

  it('no overlaps, no holes: each window style in its own computer’s engine', () => {
    expect(new Set(engines('overlap.mjs'))).toEqual(new Set(['msedge', 'webkit']))
  })

  it('drawn edges, a picture’s arrival, the first paint, a very long list, writing on the Shelf, Clipboard’s Recent, the pop-up, the note: in the engines Ithmo runs in', () => {
    for (const script of ['drawn-edges.mjs', 'picture-arrives.mjs', 'first-paint.mjs', 'long-list.mjs', 'grid-speed.mjs', 'shelf-note.mjs', 'clip-recent.mjs', 'popup.mjs', 'window-note.mjs']) expect(new Set(engines(script)), script).toEqual(new Set(['msedge', 'webkit']))
  })

  it('a check that’s split is run whole: every part is somebody’s', () => {
    const split = onPush.filter((job) => job.runs.some((r) => r.includes('--part=')))
    expect(split.length).toBeGreaterThan(0)
    for (const { id, parts, runs } of split) {
      expect(runs.filter((r) => r.includes('--part=')).every((r) => r.includes('--part=${{ matrix.part }}')), id).toBe(true)
      expect(parts, id).toEqual(parts.map((_, i) => `${i + 1}/${parts.length}`))
    }
  })

  it('one job has everything that needs a Mac: GitHub gives this repo one or two at a time', () => {
    expect(onPush.filter((job) => job.on.includes('macos')).map((job) => job.id)).toHaveLength(1)
  })

  it('a push cancels an older push of its branch, never a run somebody started by hand', () => {
    expect(yml).toMatch(/^ {2}group: ui-\$\{\{ inputs\.mac && 'mac' \|\| 'all' \}\}-\$\{\{ github\.event_name == 'workflow_dispatch' && github\.run_id \|\| github\.ref \}\}$/m)
  })

  // GitHub has few Macs, and every branch that asked for them on each push kept the others waiting (DECISIONS 666)
  it('a push never asks for a Mac, in any workflow; mac.yml starts all of them', () => {
    const files = ['check', 'ui', 'e2e', 'build', 'scan', 'phones']
    const all = readFileSync('.github/workflows/mac.yml', 'utf8')
    for (const f of files) {
      const text = readFileSync(`.github/workflows/${f}.yml`, 'utf8')
      const jobs = text.slice(text.indexOf('\njobs:')).split(/\n(?= {2}[\w-]+:\n)/)
      for (const job of jobs.filter((j) => j.includes('macos-'))) {
        const byHand = /^ {4}if: .*(?<!!)inputs\.mac\b/m.test(job)
        const lines = job.split('\n').filter((l) => l.includes('macos-') && !l.trim().startsWith('#'))
        expect(byHand || lines.every((l) => l.includes('inputs.mac && ')), `${f}: ${job.split(':')[0].trim()}`).toBe(true)
      }
      expect(all, f).toContain(`uses: ./.github/workflows/${f}.yml\n    with:\n      mac: true`)
    }
  })

  it('every script it runs is there', () => {
    const scripts = jobs.flatMap((job) => job.runs.flatMap((r) => r.match(/scripts\/[\w.-]+/g) ?? []))
    expect(scripts.filter((s) => !existsSync(s))).toEqual([])
  })
})
