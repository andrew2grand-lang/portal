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

/** A token as a colour over a ground: plain hex, or rgb(r g b / a) laid on the ground */
const flat = (b: string, name: string, ground: string): string => {
  const v = b.match(new RegExp(`--${name}:\\s*([^;]+);`))?.[1].trim() ?? ''
  const m = v.match(/^rgb\(\s*(\d+)\s+(\d+)\s+(\d+)\s*\/\s*([\d.]+)\s*\)$/)
  if (!m) {
    const short = v.match(/^#([0-9a-f])([0-9a-f])([0-9a-f])$/i)
    return short ? '#' + short[1] + short[1] + short[2] + short[2] + short[3] + short[3] : hex(b, name)
  }
  const a = Number(m[4])
  const mix = [1, 3, 5].map((i, k) => Math.round(Number(m[k + 1]) * a + parseInt(ground.slice(i, i + 2), 16) * (1 - a)))
  return '#' + mix.map((c) => c.toString(16).padStart(2, '0')).join('')
}

describe('contrast, dark (WCAG AA)', () => {
  const card = hex(dark, 'surface-card')
  const ground = hex(dark, 'window-first-paint')
  for (const t of ['text-1', 'text-2', 'text-3', 'text-read', 'text-link', 'text-danger', 'text-send', 'key-sm-text', 'log-text', 'log-time', 'log-tag']) {
    it(`--${t} on the card and the ground ≥ 4.5`, () => {
      expect(ratio(hex(dark, t), card)).toBeGreaterThanOrEqual(4.5)
      expect(ratio(hex(dark, t), ground)).toBeGreaterThanOrEqual(4.5)
    })
  }
  it('the main key’s words on the white key ≥ 4.5', () => {
    expect(ratio(hex(dark, 'key-ink-text'), '#ececec')).toBeGreaterThanOrEqual(4.5)
  })
  for (const t of ['status-on', 'status-active', 'status-away', 'status-waiting']) {
    it(`--${t} dot on the card ≥ 3`, () => {
      expect(ratio(hex(dark, t), card)).toBeGreaterThanOrEqual(3)
    })
  }
})

describe('contrast, light (WCAG AA)', () => {
  for (const t of ['text-1', 'text-2', 'text-3', 'text-read', 'text-link', 'text-danger']) {
    it(`--${t} on white ≥ 4.5`, () => {
      expect(ratio(hex(light, t), '#ffffff')).toBeGreaterThanOrEqual(4.5)
    })
  }
})

/* Mission 10 §10: Ready to send's tiles: a folder's count and "Counting…" sit on the tile's ground;
   the type's letters and a picture's glyph on the page, here and on Received (Mission 11 §4.3) */
describe('the Ready to send grid’s tiles and the file page, contrast (WCAG AA)', () => {
  for (const [theme, b] of [['light', light], ['dark', dark]] as const) {
    for (const t of ['text-1', 'text-2']) {
      it(`${theme}: --${t} on --ready-tile-bg ≥ 4.5`, () => {
        expect(ratio(hex(b, t), hex(b, 'ready-tile-bg'))).toBeGreaterThanOrEqual(4.5)
      })
    }
    it(`${theme}: the letters on the page ≥ 4.5 (--text-1 at both ends of its shade), the sign of a file without a type ≥ 3 (--text-2)`, () => {
      for (const page of ['page-1', 'page-2']) {
        expect(ratio(hex(b, 'text-1'), hex(b, page))).toBeGreaterThanOrEqual(4.5)
        expect(ratio(hex(b, 'text-2'), hex(b, page))).toBeGreaterThanOrEqual(3)
      }
    })
    it(`${theme}: the × on its small key ≥ 4.5`, () => {
      expect(ratio(hex(b, 'text-1'), hex(b, 'ready-remove-bg'))).toBeGreaterThanOrEqual(4.5)
    })
    it(`${theme}: a tile’s ground is told apart from the card (its edge or its colour)`, () => {
      expect(hex(b, 'ready-tile-bg')).not.toBe(hex(b, 'surface-card'))
    })
  }
})

/* Mission 12, items 9 and 41: the one red of every key that ends or deletes something after a question */
describe('the red key, contrast (WCAG AA)', () => {
  const steps = (b: string) => [...((b.includes('--key-remove-face:') ? b : light).match(/--key-remove-face:\s*linear-gradient\((.+)\);/)?.[1] ?? '').matchAll(/#[0-9a-f]{6}/g)].map(([v]) => v)
  for (const [theme, b] of [['light', light], ['dark', dark]] as const) {
    it(`${theme}: its white words ≥ 4.5 on every step of it`, () => {
      expect(steps(b).length).toBeGreaterThanOrEqual(2)
      for (const step of steps(b)) expect(ratio(hex(light, 'key-remove-text'), step), step).toBeGreaterThanOrEqual(4.5)
    })
  }
  it('it never gets lighter under the pointer', () => {
    expect(Number(light.match(/--key-remove-hover:\s*brightness\(([\d.]+)\)/)?.[1])).toBeLessThanOrEqual(1)
    expect(dark).not.toContain('--key-remove-hover')
  })
})

/* Mission 11 §7.1: Ithmo's pop-up over the desktop has colours of its own; and once, for it's always dark
   (Mission 12, item 38) */
describe('the pop-up, contrast (WCAG AA)', () => {
  it('its words and the words on its keys ≥ 4.5, also under the pointer', () => {
    const on = [['pop-text', 'pop-bg'], ['pop-text-2', 'pop-bg'], ...['face', 'hover'].flatMap((f) => [['pop-text', `pop-key-${f}`], ['pop-main-text', `pop-main-${f}`]])]
    for (const [text, ground] of on) expect(ratio(hex(light, text), hex(light, ground)), `${text} on ${ground}`).toBeGreaterThanOrEqual(4.5)
  })
  it('its signs ≥ 3, and its edge told apart from a page of its own colour (1.5)', () => {
    for (const sign of ['pop-ok', 'pop-warn']) expect(ratio(hex(light, sign), hex(light, 'pop-bg')), sign).toBeGreaterThanOrEqual(3)
    expect(ratio(hex(light, 'pop-hair'), hex(light, 'pop-bg'))).toBeGreaterThanOrEqual(1.5)
  })
  it('the dark theme has none of its own', () => {
    expect(dark).not.toMatch(/--pop-/)
  })
})

/* Mission 11 §10: the values that lost their blue, and what is written or drawn on them */
describe('the words on what changed in dark, contrast (WCAG AA)', () => {
  for (const [theme, b] of [['light', light], ['dark', dark]] as const) {
    it(`${theme}: a choice card’s words ≥ 4.5: --text-2 on a plain one, --text-1 on the chosen one`, () => {
      expect(ratio(hex(b, 'text-2'), flat(b, 'choice-bg', hex(b, 'sheet-bg')))).toBeGreaterThanOrEqual(4.5)
      expect(ratio(hex(b, 'text-1'), hex(b, 'choice-on-bg'))).toBeGreaterThanOrEqual(4.5)
    })
    it(`${theme}: a tick on a ticked box or badge ≥ 3 (--text-on-ink on every step of --tickbox-on)`, () => {
      const steps = [...(b.match(/--tickbox-on:\s*linear-gradient\([^,]+,\s*(.+)\);/)?.[1] ?? '').matchAll(/#[0-9a-f]{6}|--ink-\d+/g)].map(([v]) => (v.startsWith('#') ? v : hex(light, v.slice(2))))
      expect(steps).toHaveLength(2)
      for (const step of steps) expect(ratio(hex(b, 'text-on-ink'), step)).toBeGreaterThanOrEqual(3)
    })
  }
  it('dark: the file’s sign on the tile that can’t take anything ≥ 3', () => {
    expect(ratio(hex(dark, 'drop-tile-off-text'), hex(dark, 'drop-tile-off-face'))).toBeGreaterThanOrEqual(3)
  })
})

/* Owner's call (20 Dec, before beta.4): a computer that is asleep, off or paused is dimmed
   in its tile only. Its name and its status keep AA, wherever the row sits (the card, the
   window's ground, or the tray behind the row). */
describe('a dimmed computer’s words, contrast (WCAG AA)', () => {
  for (const [theme, b] of [['light', light], ['dark', dark]] as const) {
    const grounds = [hex(b, 'surface-card'), hex(b, 'window-first-paint')]
    grounds.push(...grounds.map((g) => flat(b, 'tray-bg', g)))
    for (const t of ['pick-off-name', 'pick-off-meta', 'share-off-note']) {
      it(`${theme}: --${t} on every ground it can sit on ≥ 4.5`, () => {
        for (const g of grounds) expect(ratio(hex(b, t), g)).toBeGreaterThanOrEqual(4.5)
      })
    }
  }
})

// Mission 12, item 44: "the rings around the drop tile" are among what the owner likes as it is
describe('the rings around the drop area stay as they are', () => {
  const stage = readFileSync('src/window/stage/Stage.module.css', 'utf8')
  it.each([
    ['light', light, 'rgb(20 30 60 / 0.06)', 'rgb(20 30 60 / 0.08)'],
    ['dark', dark, 'rgb(255 255 255 / 0.05)', 'rgb(255 255 255 / 0.07)'],
  ])('%s', (_, b, outer, inner) => {
    expect(b).toContain(`--well-ring-outer: ${outer};`)
    expect(b).toContain(`--well-ring-inner: ${inner};`)
  })
  it('two of them, the outer one and the inner one', () => {
    const ring = (n: number) => stage.slice(stage.indexOf(`.rings span:nth-child(${n}) {`)).split('}')[0]
    expect(ring(1)).toContain('1px solid var(--well-ring-outer)')
    expect(ring(2)).toContain('1px solid var(--well-ring-inner)')
  })
})
