/* Mission 09 §8.3: WCAG AA for all text in both themes, fixed in the tokens
   (never one-off overrides). Reads tokens.css and checks each text colour on
   the surfaces it sits on: 4.5:1 for text, 3:1 for status dots and icons. */
import { readFileSync } from 'node:fs'
import { describe, expect, it } from 'vitest'

const css = readFileSync('src/styles/tokens.css', 'utf8')
const darkStart = css.indexOf(":root[data-theme='dark'] {")
const block = (from: number) => css.slice(from, css.indexOf('\n}', from))
const light = block(css.indexOf(':root {'))
const dark = block(darkStart)

/** A token's own hex value in a block (following var() to the light block's palette) */
function hex(b: string, name: string): string {
  const m = b.match(new RegExp(`--${name}:\\s*([^;]+);`))
  if (!m) throw new Error(`--${name} not in the block`)
  const v = m[1].trim()
  const ref = v.match(/^var\(--([a-z0-9-]+)\)$/)
  if (ref) return hex(b.includes(`--${ref[1]}:`) ? b : light, ref[1])
  if (!/^#[0-9a-f]{6}$/i.test(v)) throw new Error(`--${name} is not a plain colour: ${v}`)
  return v
}
function luminance(h: string): number {
  const [r, g, b] = [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16) / 255).map((c) => (c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4))
  return 0.2126 * r + 0.7152 * g + 0.0722 * b
}
const ratio = (a: string, b: string) => {
  const [x, y] = [luminance(a), luminance(b)].sort((m, n) => n - m)
  return (x + 0.05) / (y + 0.05)
}

describe('contrast, dark (WCAG AA)', () => {
  const card = hex(dark, 'surface-card')
  const ground = hex(dark, 'window-first-paint')
  for (const t of ['text-1', 'text-2', 'text-3', 'text-link', 'text-danger', 'text-send', 'key-sm-text', 'log-text', 'log-time']) {
    it(`--${t} on the card and the ground ≥ 4.5`, () => {
      expect(ratio(hex(dark, t), card)).toBeGreaterThanOrEqual(4.5)
      expect(ratio(hex(dark, t), ground)).toBeGreaterThanOrEqual(4.5)
    })
  }
  it('the main key’s words on the white key ≥ 4.5', () => {
    expect(ratio(hex(dark, 'key-ink-text'), '#e3e7ee')).toBeGreaterThanOrEqual(4.5)
  })
  for (const t of ['status-on', 'status-active', 'status-away', 'status-waiting']) {
    it(`--${t} dot on the card ≥ 3`, () => {
      expect(ratio(hex(dark, t), card)).toBeGreaterThanOrEqual(3)
    })
  }
})

describe('contrast, light (WCAG AA)', () => {
  for (const t of ['text-1', 'text-2', 'text-3', 'text-link', 'text-danger']) {
    it(`--${t} on white ≥ 4.5`, () => {
      expect(ratio(hex(light, t), '#ffffff')).toBeGreaterThanOrEqual(4.5)
    })
  }
})
