// Mission 11 §12.6: macOS 14 is the oldest Ithmo runs on, and nobody can try it there any more: GitHub's
// last macOS 14 computers went on 2 November 2026 (actions/runner-images issue 13518), so the checks run
// on macOS 15, the oldest it has. The window is drawn by the system's own WebKit; on macOS 14.0 that's
// Safari 17.0's. So this looks for what came to WebKit after it: a new one fails here, until somebody has
// looked at what the window is like without it.
import { readdirSync, readFileSync, statSync } from 'node:fs'
import { join } from 'node:path'
import { describe, expect, it } from 'vitest'

const root = join(import.meta.dirname, '..')

/** [what, the Safari it came with, how it's found, and where it may be used: what the window is like without it] */
const NEWER: [string, number, RegExp, string?][] = [
  ['text-wrap: balance', 17.5, /text-wrap(?:-style)?:\s*balance/, 'lines break as they always did'],
  ['text-wrap: pretty', 26, /text-wrap(?:-style)?:\s*pretty/, 'a last line may have one word'],
  ['scrollbar-width', 18.2, /scrollbar-width:/, 'a Mac’s own scroll bars, over the page and only while it moves; where there must be none, ::-webkit-scrollbar says so too'],
  ['scrollbar-color', 26.2, /scrollbar-color:/, 'the system’s own colour'],
  ['field-sizing', 26.2, /field-sizing:/, 'the box to write in stays one line high and scrolls'],
  ['light-dark()', 17.5, /\blight-dark\(/],
  ['@starting-style', 17.5, /@starting-style/],
  ['transition-behavior', 18, /transition-behavior:|\ballow-discrete\b/],
  ['view transitions', 18, /@view-transition|startViewTransition/],
  ['relative colours with currentcolor', 18, /\((?:from) currentcolor/i],
  ['animations driven by scrolling', 26, /animation-timeline:|\b(?:scroll|view)-timeline/],
  ['anchor positioning', 26, /\banchor-name:|\bposition-anchor:|\banchor\(/],
  ['scrollbar-gutter', 18.2, /scrollbar-gutter:/],
  ['content-visibility', 18, /content-visibility:/],
  ['interpolate-size, calc-size()', 99, /interpolate-size:|\bcalc-size\(/],
  ['contrast-color(), shape(), sibling-index(), if()', 26, /\b(?:contrast-color|shape|sibling-index|sibling-count)\(|:\s*if\(/],
  ['text-box', 18.2, /\btext-box(?:-trim|-edge)?:/],
  ['Promise.withResolvers, Promise.try', 17.4, /\bPromise\.(?:withResolvers|try)\b/],
  ['Object.groupBy, Map.groupBy', 17.4, /\b(?:Object|Map)\.groupBy\b/],
  ['requestIdleCallback', 99, /\brequestIdleCallback\b/],
  ['iterator helpers', 18.4, /\.(?:values|keys|entries)\(\)\s*\.(?:map|filter|take|drop|flatMap|reduce|toArray|forEach|some|every|find)\(/],
  ['RegExp.escape', 18.2, /\bRegExp\.escape\b/],
  ['checkVisibility', 17.4, /\.checkVisibility\(/],
  ['Uint8Array to and from base64', 18.2, /\bUint8Array\.from(?:Base64|Hex)\b|\.to(?:Base64|Hex)\(/],
  ['URL.parse', 18, /\bURL\.parse\(/],
  ['Temporal', 99, /\bTemporal\./],
]

function files(path: string): string[] {
  if (path === 'src/styles/legacy' || path === 'src/dev') return []
  if (statSync(join(root, path)).isDirectory()) return readdirSync(join(root, path)).flatMap((n) => files(join(path, n)))
  return /\.(css|tsx?)$/.test(path) && !/\.(test|typetest)\.tsx?$/.test(path) ? [path] : []
}
/** A file's lines, without what's only said in a comment */
const code = (file: string) =>
  readFileSync(join(root, file), 'utf8')
    .replace(/\/\*[\s\S]*?\*\//g, (m) => m.replace(/[^\n]/g, ''))
    .split('\n')
    .map((l) => (file.endsWith('.css') ? l : l.replace(/(^|\s)\/\/.*/, '')))
const LINES = files('src').flatMap((file) => code(file).map((text, i) => ({ at: `${file}:${i + 1}`, text })))
const uses = (finds: RegExp) => LINES.filter((l) => finds.test(l.text)).map((l) => `${l.at}: ${l.text.trim()}`)

describe('the window on macOS 14 (WebKit of Safari 17.0)', () => {
  it('reads the window’s own files', () => {
    expect(LINES.length).toBeGreaterThan(10_000)
  })

  it.each(NEWER.filter(([, , , without]) => !without))('%s (Safari %d) isn’t used', (_, __, finds) => {
    expect(uses(finds), 'macOS 14 doesn’t have it: do without, or write down here what the window is like without it').toEqual([])
  })

  it('no scroll bar at all is said in both ways', () => {
    const found = files('src').filter((f) => f.endsWith('.css')).flatMap((file) => {
      const css = code(file).join('\n')
      const rules = css.split('}').map((rule) => rule.split('{')) // [selector, what it says]
      return rules.filter(([, says]) => /scrollbar-width:\s*none/.test(says ?? '')).map(([selector]) => ({ file, selector: selector.trim(), css }))
    })
    expect(found.length).toBeGreaterThan(0)
    for (const { file, selector, css } of found) expect(css, `${file}: ${selector}`).toContain(`${selector}::-webkit-scrollbar`)
  })
})
