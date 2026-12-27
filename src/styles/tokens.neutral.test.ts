/* Mission 11 §1.5: four things a dark theme gets wrong without anyone noticing.
   a. A grey with some blue in it. Mission 10's list of dark values forgot about twenty tokens,
      so they kept the navy of 7 Dec; here "neutral" is a number, not an opinion.
   b. A colour written into a component: it stays behind when the theme changes.
   c. A line thinner than a pixel. A Mac's screen shows a hint of it, a 1080p monitor nothing at
      all: a received file's edge was a 0.5 px shadow, so there the card had no edge.
   d. A shape a person has to find or press that can't be told from what's behind it; and, quieter,
      an icon's square, a photo and a card behind the first that melt into the card they lie on.
   All colours are read from tokens.css, the way the browser puts them together. */
import { existsSync, readdirSync, readFileSync, statSync } from 'node:fs'
import { describe, expect, it } from 'vitest'

/* ---- Reading tokens.css -------------------------------------------------------------------- */

type Tokens = Map<string, string>
type Colour = { r: number; g: number; b: number; a: number }

const css = readFileSync('src/styles/tokens.css', 'utf8').replace(/\/\*[\s\S]*?\*\//g, '')

/** The tokens of one rule of the file, from its selector on */
function rule(open: string, from = 0): Tokens {
  const start = css.indexOf(open, from) + open.length
  const body = css.slice(start, css.indexOf('}', start))
  return new Map([...body.matchAll(/--([a-z0-9-]+):\s*([^;]+);/g)].map((m) => [m[1], m[2].replace(/\s+/g, ' ').trim()]))
}
const DARK = ":root[data-theme='dark'] {"
const light = rule(':root {')
/** What dark really shows: its own values, and every light one that it doesn't replace */
const dark: Tokens = new Map([...light, ...rule(DARK)])
/** … and what it shows instead when the system asks for less transparency */
const darkSolid = rule(DARK, css.indexOf('@media (prefers-reduced-transparency'))
const THEMES = [['light', light], ['dark', dark]] as const

/** Any way to write a colour. `color-mix()` isn't one: what it mixes is looked at on its own */
const COLOUR = /#[0-9a-f]{3,8}\b|\b(?:rgba?|hsla?|hwb|lab|lch|oklab|oklch|color)\([^()]*\)/gi

function colour(text: string): Colour {
  if (text.startsWith('#')) {
    const h = text.length <= 5 ? [...text.slice(1)].map((c) => c + c).join('') : text.slice(1)
    const [r, g, b, a = 255] = (h.match(/../g) ?? []).map((x) => parseInt(x, 16))
    return { r, g, b, a: a / 255 }
  }
  const m = text.match(/^rgba?\(\s*([\d.]+)[\s,]+([\d.]+)[\s,]+([\d.]+)(?:\s*[/,]\s*([\d.]+))?\s*\)$/i)
  if (!m) throw new Error(`${text}: write it as #hex or rgb(), so that this test can read it`)
  return { r: Number(m[1]), g: Number(m[2]), b: Number(m[3]), a: m[4] === undefined ? 1 : Number(m[4]) }
}

function value(set: Tokens, name: string): string {
  const v = set.get(name)
  if (v === undefined) throw new Error(`--${name} isn’t in tokens.css`)
  // Only a name for another token: that one's value
  const ref = v.match(/^var\(--([a-z0-9-]+)\)$/)
  return ref ? value(set, ref[1]) : v
}

/* ---- a. No blue left in the dark greys ------------------------------------------------------ */

/** How far apart red, green and blue are: 0 is a pure grey */
const cast = (c: Colour) => Math.max(c.r, c.g, c.b) - Math.min(c.r, c.g, c.b)
const NEUTRAL = 4
/** Below this it isn't a colour but a grey with a cast. The palest real one in use has 43
    (the tip of the arrival's light); the navy leftovers had between 5 and 23. */
const A_REAL_COLOUR = 40

/** The paint box: nothing on screen reads it, tokens do. Its colours count for the token that uses them. */
const PALETTE = /^(brand|blue|orange|green|gray|ink)-/

/** The only names that may have a colour in dark: the approved list of brand and status colours … */
const BRAND_AND_STATUS = [
  'send*', 'land*', 'danger*', 'text-send', 'text-land', 'text-danger', 'text-link',
  'window-ground', 'welcome-ground', 'waiting-bg', 'note-bg', 'note-ring',
  'well-over-bg', 'well-over-border', 'chip-on-border',
  'ithmo-ring-1', 'ithmo-ring-3',
  'status-on', 'status-active', 'status-waiting', 'dot-on', 'badge', 'badge-bg',
  'focus-ring', 'focus-inset', 'selection', 'log-ok', 'log-warn',
  'pop-light', 'pop-ok', 'pop-warn',
]
/** … and the glows and the progress of a transfer, the same in both themes */
const GLOW_AND_PROGRESS = ['glow-*', 'key-lit-*', 'ithmo-tile-glow', 'progress-fill', 'gradient-outline', 'float-light', 'tip-edge', 'tip-glow', 'tip-tile', 'tip-run']
/** Colours that aren't the brand's but are meant, and are the same in both themes: Apple's green
    for a switch that's on, red for Remove, the blue-to-violet tile of a note, the systems' own
    window buttons, and the sky and the hill in the little photos of the pictures of where files
    land. No grey can hide here: each has to be a real colour (the second test). */
const MEANT = ['sync-on', 'key-remove-*', 'note-tile', 'traffic-*', 'caption-close-hover', 'place-sky', 'place-hill']

const LISTED = [...BRAND_AND_STATUS, ...GLOW_AND_PROGRESS, ...MEANT]
const fits = (pattern: string, name: string) => (pattern.endsWith('*') ? name.startsWith(pattern.slice(0, -1)) : name === pattern)
const listed = (name: string) => LISTED.some((p) => fits(p, name))

/** A token's colours as they reach the screen: its own, in gradients and shadows too, and those of
    the paint box it points at. Another token it points at is looked at under its own name. */
function painted(set: Tokens, name: string): string[] {
  const v = set.get(name) ?? ''
  const pointedAt = [...v.matchAll(/var\(--([a-z0-9-]+)/g)].map((m) => m[1]).filter((n) => PALETTE.test(n))
  return [...(v.match(COLOUR) ?? []), ...pointedAt.flatMap((n) => painted(set, n))]
}

describe('no blue left in the dark greys', () => {
  const names = [...dark.keys()].filter((n) => !PALETTE.test(n))
  const say = (name: string, c: string) => `--${name}: ${c} (${cast(colour(c))} apart)`

  it('every dark colour that isn’t on the list is neutral: red, green and blue within 4 of each other', () => {
    const tinted = [dark, darkSolid].flatMap((set) =>
      [...set.keys()].filter((n) => !PALETTE.test(n) && !listed(n)).flatMap((n) => painted(set, n).filter((c) => cast(colour(c)) > NEUTRAL).map((c) => say(n, c))),
    )
    expect(tinted).toEqual([])
  })

  it('a listed one holds real colours or neutral ones, no tinted grey (the welcome’s ground, the gap of the focus ring)', () => {
    const between = names
      .filter(listed)
      .flatMap((n) => painted(dark, n).filter((c) => cast(colour(c)) > NEUTRAL && cast(colour(c)) < A_REAL_COLOUR).map((c) => say(n, c)))
    expect(between).toEqual([])
  })

  it('the lists name only tokens that exist', () => {
    expect(LISTED.filter((p) => !names.some((n) => fits(p, n)))).toEqual([])
  })
})

describe('no purple while waiting (Mission 12, item 1): blue, grey and orange', () => {
  const CARD = ['waiting-bg', 'waiting-ring', 'ithmo-ring-1', 'ithmo-ring-2', 'ithmo-ring-3']
  /** Red and blue both above green: from lilac to violet, however pale */
  const purple = ({ r, g, b }: Colour) => Math.min(r, b) - g > 4
  it('knows it when it sees it', () => {
    expect(['rgb(124 110 255)', 'rgb(167 123 239)', 'rgb(170 164 214)'].map((c) => purple(colour(c)))).toEqual([true, true, true])
    expect(['rgb(94 143 255)', 'rgb(255 138 76)', 'rgb(190 186 190)', '#111111'].map((c) => purple(colour(c)))).toEqual([false, false, false, false])
  })
  it.each(THEMES)('%s: none in the card, nor in its rings', (_, set) => {
    expect(CARD.flatMap((n) => painted(set, n).filter((c) => purple(colour(c))).map((c) => `--${n}: ${c}`))).toEqual([])
  })
})

/* ---- b and c. Component files ---------------------------------------------------------------- */

function files(path: string): string[] {
  if (statSync(path).isDirectory()) return readdirSync(path).flatMap((n) => files(`${path}/${n}`))
  return /\.(css|tsx?)$/.test(path) ? [path] : []
}
/** What draws the app: not the tokens themselves, not the mock with its made-up photos, not tests */
const COMPONENTS = files('src').filter((f) => !/^src\/(styles|dev)\//.test(f) && !/\.test\.tsx?$/.test(f))

/** Spaces in place of what's taken out, so that line numbers stay right */
const blank = (s: string) => s.replace(/[^\n]/g, ' ')
/** A file without its comments (`https://` isn't one) */
function code(file: string): string {
  const text = readFileSync(file, 'utf8').replace(/\/\*[\s\S]*?\*\//g, blank)
  return file.endsWith('.css') ? text : text.replace(/(^|[^:])(\/\/.*)$/gm, (_, before: string, comment: string) => before + blank(comment))
}
const lineAt = (text: string, index: number) => text.slice(0, index).split('\n').length
/** What a rule of a stylesheet says, by its exact selector */
const ruleOf = (text: string, selector: string) => text.match(new RegExp(`(?:^|\\n)${selector.replace(/[.+[\]]/g, '\\$&')} \\{([^}]*)\\}`))?.[1] ?? ''

describe('colours live in the tokens file', () => {
  it('no component writes one itself', () => {
    const found: string[] = []
    for (const file of COMPONENTS) {
      // In a mask a colour only means "shown": #000 there is no black
      const text = code(file).replace(/(?:-webkit-)?mask(?:-[a-z]+)?\s*:[^;}]*/g, blank)
      for (const m of text.matchAll(COLOUR)) found.push(`${file}:${lineAt(text, m.index)}: ${m[0]}`)
      if (!file.endsWith('.css')) continue
      // By its name, too: "color: white"
      for (const m of text.matchAll(/(?<=:[^;{}]*[\s(,:])(?:white|black|red|green|blue|orange|yellow|purple|pink|brown|gr[ae]y|silver|navy)\b(?=[^;{}]*;)(?!-)/g))
        found.push(`${file}:${lineAt(text, m.index)}: ${m[0]}`)
    }
    expect(found).toEqual([])
  })

  it('no component reads a token that isn’t there: CSS says nothing, the line or the colour is just gone', () => {
    const all = COMPONENTS.map((file) => [file, code(file)] as const)
    // tokens.css, and what a component sets for itself (--cols, --card-w), in its CSS or its style
    const known = new Set([...light.keys(), ...dark.keys(), ...all.flatMap(([, text]) => [...text.matchAll(/--([a-z0-9-]+)['"\]]*\s*:/g)].map((m) => m[1]))])
    const found = all.flatMap(([file, text]) =>
      // `var(--x, …)` has something to fall back on
      [...text.matchAll(/var\(--([a-z0-9-]+)\s*\)/g)].filter((m) => !known.has(m[1])).map((m) => `${file}:${lineAt(text, m.index)}: --${m[1]}`),
    )
    expect(found).toEqual([])
  })

  it('no component reads the paint box (--gray-…, --ink-…): dark has no values of its own for it', () => {
    const found = COMPONENTS.flatMap((file) => {
      const text = code(file)
      return [...text.matchAll(/var\(--([a-z0-9-]+)/g)].filter((m) => PALETTE.test(m[1])).map((m) => `${file}:${lineAt(text, m.index)}: --${m[1]}`)
    })
    expect(found).toEqual([])
  })
})

describe('no line is thinner than a pixel, in light and dark', () => {
  const THIN = /(?<![\d.])0?\.\d*[1-9]\d*px/g

  it('no edge, ring or shadow in tokens.css', () => {
    const found = THEMES.flatMap(([theme, set]) => [...set].flatMap(([name, v]) => (v.match(THIN) ?? []).map((px) => `${theme}: --${name}: ${px}`)))
    expect(found).toEqual([])
  })

  it('no border, outline, shadow, line or stroke in a component', () => {
    const found: string[] = []
    for (const file of COMPONENTS) {
      const text = code(file)
      // What can be the edge of something, or a line on its own. A nudge of half a pixel
      // (translate, letter-spacing) is something else.
      const lines = file.endsWith('.css')
        ? /(?:^|[;{\s])(?:border|outline|box-shadow|filter|(?:min-|max-)?(?:height|width|block-size|inline-size)|stroke-width|text-decoration-thickness|--)[a-z0-9-]*\s*:[^;{}]*/g
        : /(?:border|outline|boxShadow|filter|height|width)[A-Za-z]*\s*[:=][^\n]*/g
      for (const m of text.matchAll(lines)) for (const px of m[0].match(THIN) ?? []) found.push(`${file}:${lineAt(text, m.index + m[0].indexOf(px))}: ${px}`)
      // An SVG line below 1 is thinner than a pixel as soon as its drawing isn't enlarged
      for (const m of text.matchAll(/stroke(?:-w|W)idth\s*[:=]\s*["'{]*\s*0?\.\d+/g)) found.push(`${file}:${lineAt(text, m.index)}: ${m[0]}`)
    }
    expect(found).toEqual([])
  })
})

/* ---- d. What a person has to find or press is seen -------------------------------------------- */

const over = (ground: Colour, c: Colour): Colour => {
  const mix = (under: number, top: number) => top * c.a + under * (1 - c.a)
  return { r: mix(ground.r, c.r), g: mix(ground.g, c.g), b: mix(ground.b, c.b), a: 1 }
}
function luminance(c: Colour): number {
  const [r, g, b] = [c.r, c.g, c.b].map((x) => x / 255).map((x) => (x <= 0.04045 ? x / 12.92 : ((x + 0.055) / 1.055) ** 2.4))
  return 0.2126 * r + 0.7152 * g + 0.0722 * b
}
function ratio(a: Colour, b: Colour): number {
  const [x, y] = [luminance(a), luminance(b)].sort((m, n) => n - m)
  return (x + 0.05) / (y + 0.05)
}

/** A face's colours: one, or every stop of its gradient */
const faces = (set: Tokens, names: string[]) => names.flatMap((n) => (value(set, n).match(COLOUR) ?? []).map(colour))
/** An edge's colour: the token is a colour, or a shadow with a ring of a pixel or more in it */
function edge(set: Tokens, name: string): Colour | null {
  const v = value(set, name)
  const ring = v.match(new RegExp(`0 0 0 (?:[1-9][\\d.]*)px (${COLOUR.source})`, 'i'))?.[1]
  const plain = v.match(new RegExp(`^(?:${COLOUR.source})$`, 'i'))?.[0]
  return ring || plain ? colour((ring ?? plain)!) : null
}

/** What lies behind: a token's colour, or the clipboard switch's place: its tray at the right end of
    the tabs' row, on the window's ground, with the light theme's lilac wash (top right) at its strongest */
function behind(set: Tokens, ground: string): Colour {
  if (ground !== 'the tray beside the tabs') return colour(value(set, ground))
  const layers = value(set, 'window-ground')
  const wash = layers.match(/at 100% 0%, (rgb\([^)]*\))/)?.[1]
  // The washes are see-through, written as rgb(); the first #hex is the ground under them, at the top
  const bare = colour(layers.match(/#[0-9a-f]{3,8}/i)![0])
  return over(wash ? over(bare, colour(wash)) : bare, colour(value(set, 'tray-bg')))
}

const EDGE = 3
const FACE = 1.3

/** A thing to find or press: its face (every stop of a gradient), its edge, what it lies on, and the
    file that draws it, with the CSS rules that must keep the edge (under the keyboard's ring too) */
interface Shape {
  what: string
  face: string[]
  edge?: string
  on: string[]
  file: string
  rules?: string[]
}
/* The big card and the grid's tile aren't here: they're grounds that things lie on, nobody has to
   find or press them, and their quiet edges are approved as they are (in dark 1.22 : 1 for the card,
   1.60 : 1 for the tile). The page and the folder that lie on them are here. */
const SHAPES: Shape[] = [
  { what: 'the file page', face: ['page-1', 'page-2'], edge: 'page-edge', on: ['surface-card', 'ready-tile-bg'], file: 'src/components/FileArt/FileArt.tsx' },
  {
    what: 'the folder',
    face: ['folder-back', 'folder-front-1', 'folder-front-2'],
    edge: 'folder-edge',
    on: ['surface-card', 'ready-tile-bg'],
    file: 'src/components/FolderArt/FolderArt.tsx',
  },
  {
    what: 'a tick box that isn’t ticked',
    face: ['key-face'],
    edge: 'check-edge',
    on: ['surface-card', 'setcard-bg', 'sheet-bg'],
    file: 'src/components/Checkbox/Checkbox.module.css',
    rules: ['.box', '.input:focus-visible + .box'],
  },
  {
    what: 'a switch that’s off',
    face: ['toggle-off'],
    edge: 'toggle-track-shadow-off',
    on: ['surface-card', 'setcard-bg', 'sheet-bg'],
    file: 'src/components/Switch/Switch.module.css',
    rules: ['.track', '.input:focus-visible + .track'],
  },
  {
    what: 'the clipboard switch, off',
    face: ['sync-off'],
    on: ['the tray beside the tabs', 'surface-card'],
    file: 'src/components/SyncToggle/SyncToggle.module.css',
    rules: ['.switch'],
  },
  {
    what: '“Show it as”, the one not chosen',
    face: ['choice-bg'],
    edge: 'choice-ring',
    on: ['sheet-bg'],
    file: 'src/window/Welcome.module.css',
    rules: ['.choice', '.choice:focus-visible'],
  },
  {
    what: '“Is this your computer?”, a card not chosen',
    face: ['pick-on-bg'],
    edge: 'choice-ring',
    on: ['surface-card'],
    file: 'src/window/stage/Stage.module.css',
    rules: ['.ownerCard', '.ownerCard:focus-visible'],
  },
]

describe('what a person has to find or press is seen: an edge of 3 : 1 or a face of 1.3 : 1 against what’s behind', () => {
  for (const { what, face, edge: edgeToken, on, file, rules } of SHAPES) {
    for (const [theme, set] of THEMES) {
      for (const ground of on) {
        it(`${theme}: ${what}, on ${ground.includes(' ') ? ground : `--${ground}`}`, () => {
          const back = behind(set, ground)
          // The edge is drawn on the shape itself, so what shows there is the edge over the face
          const stops = faces(set, face).map((f) => over(back, f))
          const line = edgeToken ? edge(set, edgeToken) : null
          const faceRatio = Math.min(...stops.map((f) => ratio(f, back)))
          const edgeRatio = line ? Math.min(...stops.map((f) => ratio(over(f, line), back))) : 0
          expect(faceRatio >= FACE || edgeRatio >= EDGE, `face ${faceRatio.toFixed(2)} : 1, edge ${line ? `${edgeRatio.toFixed(2)} : 1` : 'none'}`).toBe(true)
        })
      }
    }

    it(`${what}: drawn with these colours`, () => {
      expect(existsSync(file), `${file} isn’t there`).toBe(true)
      const text = code(file)
      // Without rules (a drawing): anywhere in the file
      const parts = rules ? rules.map((r) => ruleOf(text, r)) : [text]
      for (const name of face) expect(parts[0].includes(`var(--${name})`), `${file} ${rules?.[0] ?? ''} doesn’t use --${name}`).toBe(true)
      if (edgeToken) parts.forEach((p, i) => expect(p.includes(`var(--${edgeToken})`), `${file} ${rules?.[i] ?? ''} doesn’t use --${edgeToken}`).toBe(true))
    })
  }
})

/* ---- … and what only has to be told apart is ---------------------------------------------------- */

/** Nobody has to press these, so their line is quiet; but it says something. A card behind the first
    says "there's more", and the line round a photo says where a pale picture ends on white, or a dark
    one on black. About the same in both themes: light had a third of dark's. */
const QUIET_EDGE = 1.5
const QUIET = [
  { what: 'a card behind the first one, on Received', edge: 'doc-behind-ring', on: 'surface-card', file: 'src/window/stage/Stage.module.css', rule: '.successBehind' },
  { what: 'a photo’s frame, on Received', edge: 'photo-shadow', on: 'surface-card', file: 'src/window/stage/Stage.module.css', rule: '.successPhoto' },
  { what: 'a photo in the send list', edge: 'ready-photo-edge', on: 'surface-card', file: 'src/window/stage/ReadyGrid.module.css', rule: '.tile[data-picture]::after' },
]

describe('what only has to be told apart has a quiet edge of 1.5 : 1, in light and dark', () => {
  for (const { what, edge: edgeToken, on, file, rule: selector } of QUIET) {
    it(`${what}: drawn with it`, () => {
      expect(ruleOf(code(file), selector), `${file} ${selector}`).toContain(`box-shadow: var(--${edgeToken})`)
    })
    for (const [theme, set] of THEMES) {
      it(`${theme}: ${what}`, () => {
        const back = colour(value(set, on))
        const line = edge(set, edgeToken)
        const got = line ? ratio(over(back, line), back) : 0
        expect(got, `--${edgeToken}: ${got.toFixed(2)} : 1`).toBeGreaterThanOrEqual(QUIET_EDGE)
      })
    }
  }

  it('every icon’s square has the quiet line round it (History’s had none: in dark a shade on a shade, 1.08 : 1)', () => {
    /** A box-shadow that's a token with a ring of a pixel or more, in both themes */
    const ringed = (shadow: string) => {
      const name = shadow.match(/^var\(--([a-z0-9-]+)\)$/)?.[1]
      return !!name && THEMES.every(([, set]) => edge(set, name))
    }
    const bare: string[] = []
    for (const file of COMPONENTS.filter((f) => f.endsWith('.css'))) {
      const rules = [...code(file).matchAll(/([^{}]+)\{([^{}]*)\}/g)].map(([, selector, body]) => {
        const last = selector.trim().split(/[\s>+~]+/).pop()!
        return { selector: selector.trim(), of: last.match(/^\.[\w-]+/)?.[0], shadow: body.match(/box-shadow:\s*([^;]+)/)?.[1].trim(), square: /background:\s*var\(--surface-icon/.test(body) }
      })
      for (const { selector, of } of rules.filter((r) => r.square)) {
        const shadows = rules.filter((r) => r.of === of && r.shadow && !/:focus|data-preview/.test(r.selector)).map((r) => r.shadow!)
        if (!shadows.length || !shadows.every(ringed)) bare.push(`${file}: ${selector}`)
      }
    }
    expect(bare).toEqual([])
  })
})
