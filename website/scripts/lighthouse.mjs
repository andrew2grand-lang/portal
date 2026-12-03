// Lighthouse, mobile and desktop, against the built site served compressed
// (npm run build && npm run serve). Prints the scores and the main metrics,
// and writes a short summary to shots/lighthouse.json.
//   node scripts/lighthouse.mjs [--url=http://localhost:5192/] [--runs=3]
import { execFileSync } from 'node:child_process'
import { mkdtempSync, readFileSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'

const arg = (name, fallback) => process.argv.find((a) => a.startsWith(`--${name}=`))?.slice(name.length + 3) ?? fallback
const url = arg('url', 'http://localhost:5192/')
const runs = Number(arg('runs', '3'))
const dir = mkdtempSync(join(tmpdir(), 'ithmo-lh-'))
const summary = {}

for (const form of ['mobile', 'desktop']) {
  const results = []
  for (let i = 0; i < runs; i++) {
    const out = join(dir, `${form}-${i}.json`)
    execFileSync(
      'npx',
      ['lighthouse', url, '--quiet', '--output=json', `--output-path=${out}`, '--chrome-flags=--headless=new', '--only-categories=performance,accessibility,best-practices,seo', ...(form === 'desktop' ? ['--preset=desktop'] : [])],
      { stdio: 'inherit' },
    )
    const r = JSON.parse(readFileSync(out, 'utf8'))
    const a = r.audits
    results.push({
      performance: Math.round(r.categories.performance.score * 100),
      accessibility: Math.round(r.categories.accessibility.score * 100),
      bestPractices: Math.round(r.categories['best-practices'].score * 100),
      seo: Math.round(r.categories.seo.score * 100),
      fcp: a['first-contentful-paint'].displayValue,
      lcp: a['largest-contentful-paint'].displayValue,
      tbt: a['total-blocking-time'].displayValue,
      cls: a['cumulative-layout-shift'].displayValue,
      si: a['speed-index'].displayValue,
      bytes: Math.round(a['total-byte-weight'].numericValue / 1024) + ' KB',
    })
  }
  // The median run by performance
  results.sort((x, y) => x.performance - y.performance)
  summary[form] = { median: results[Math.floor(results.length / 2)], runs: results.map((r) => r.performance) }
  console.log(form, JSON.stringify(summary[form]))
}
writeFileSync('shots/lighthouse.json', JSON.stringify({ url, date: new Date().toISOString(), ...summary }, null, 2) + '\n')
