// What the look checks (frames, overlap, ready-grid) still find wrong today, and which section of
// Mission 11 fixes it. The checks were built before the fixes (§1, §15 step 2): this list is the
// proof that they work, and what lets CI be green meanwhile.
//
// Three rules, so that nothing hides behind the list and nothing is forgotten on it:
//   - a listed failure is said, and doesn't fail the run;
//   - anything else that goes wrong fails it, in a listed case too (`what`, `when`);
//   - a line that is no longer true fails it: "take it off the list". So each fix removes its line.
//
// A line: { check, case, why, section }, and when it isn't the whole case:
//   what   which of the check's promises is broken (the word before the colon in what it prints)
//   when   only there: { engine: 'webkit' | 'chromium', os, theme, size, … }
// A list of cases, or of values in `when`, is short for one line each.

/** @type {{ check: string, case: string | string[], what?: string, when?: Record<string, string | string[]>, why: string, section: string }[]} */
export const KNOWN = []

/** One line per case and per place: what the lists in an entry are short for */
function spread(known) {
  return known.flatMap((k) => {
    let whens = [{}]
    for (const [key, want] of Object.entries(k.when ?? {})) whens = whens.flatMap((w) => [want].flat().map((v) => ({ ...w, [key]: v })))
    return [k.case].flat().flatMap((name) => whens.map((when) => ({ ...k, case: name, when })))
  })
}

/**
 * Keeps the books of one check's run: `run` for every case as it's run, `done` at the end.
 * `cases`: every case the check has, run this time or not (without it: the ones that were run), so a
 * line whose case was renamed or misspelt is noticed: it could never come off.
 * @param {string} check
 * @param {{ known?: typeof KNOWN, cases?: string[], log?: (line: string) => void, verbose?: boolean }} [options]
 */
export function ledger(check, { known = KNOWN, cases, log = console.log, verbose = false } = {}) {
  const lines = spread(known)
    .filter((k) => k.check === check)
    .map((k) => ({ ...k, ran: 0, failed: 0, first: '' }))
  const names = new Set(cases)
  const covers = (k, p) => !k.what || k.what === p.what
  const at = (where) => Object.values(where).filter((v) => v !== '' && v !== undefined).join(' · ')
  const say = (p) => (p.what ? `${p.what}: ${p.text}` : p.text)
  let runs = 0
  let failed = 0

  return {
    /** One case, run once. `where`: { engine, os, theme, size, … }; `problems`: [{ what, text }], empty when all is well */
    run(name, where = {}, problems = []) {
      runs++
      if (!cases) names.add(name)
      const label = [name, at(where)].filter(Boolean).join(' · ')
      const about = lines.filter((k) => k.case === name && Object.entries(k.when).every(([key, v]) => String(where[key]) === String(v)))
      for (const k of about) {
        k.ran++
        const mine = problems.filter((p) => covers(k, p))
        if (!mine.length) continue
        k.failed++
        k.first ||= `${at(where)}: ${say(mine[0])}`
      }
      const fresh = problems.filter((p) => !about.some((k) => covers(k, p)))
      if (fresh.length) {
        failed++
        log(`✗ ${label}`)
        for (const p of fresh) log(`    ${say(p)}`)
      } else if (verbose) log(`${problems.length ? '~' : '✓'} ${label}`)
    },
    /** Says what is known and what has to come off the list; how many things fail this run (0: none) */
    done() {
      const known = lines.filter((k) => k.failed)
      const stale = lines.filter((k) => k.ran && !k.failed)
      const lost = lines.filter((k) => !names.has(k.case))
      const line = (k) => [k.case, k.what, at(k.when)].filter(Boolean).join(' · ')
      if (known.length) log(`\n${known.length} known failure${known.length > 1 ? 's' : ''} (scripts/known-failures.mjs), not counted:`)
      for (const k of known) log(`~ ${k.section} ${line(k)}: ${k.why}\n    ${k.failed} of ${k.ran}; ${k.first}`)
      for (const k of stale) log(`✗ this works now, take it off the list (scripts/known-failures.mjs): ${line(k)} (${k.section})`)
      for (const k of lost) log(`✗ no such case any more (scripts/known-failures.mjs): ${line(k)} (${k.section})`)
      const all = failed + stale.length + lost.length
      log(`\n${check}: ${runs} runs, ${failed} with something new wrong, ${known.length} known, ${stale.length + lost.length} to take off the list`)
      return all
    },
  }
}

/** `--part=2/4`: the cases of that part, whole, so that a listed one is judged in one place */
export function partOf(names, spec) {
  if (!spec) return [...names]
  const [, n, of] = /^(\d+)\/(\d+)$/.exec(spec) ?? []
  if (!n || Number(n) < 1 || Number(n) > Number(of)) throw new Error(`--part=${spec}: say which part of how many, as in --part=1/4`)
  return names.filter((_, i) => i % Number(of) === Number(n) - 1)
}
