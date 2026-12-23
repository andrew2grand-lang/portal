// The pop-up over the desktop, frame by frame (Mission 11 §7.1): what a recording of it says about one
// thing it did. popup.mjs records the real page; this only judges, so the rules can be tried on
// made-up recordings (popup-judge.test.ts).
//
// A recording: [{ ms, shapes, pieces }], one for each frame drawn. `shapes`: the pop-ups there are, each
// { x, y, w, h, o (how much of it shows, 0 to 1), clips (it hides what's beyond its edge) }. `pieces`:
// what's on them, each { kind: icon | title | line | keys, name, x, y, w, h, o }. Its place: { foot (its
// lower edge), middle, small, open (how wide it said it is) }. All in px.

/** What's fainter than this nobody sees */
const SEEN = 0.05
/** Its lower edge and its middle may be off by this much */
const STEADY = 0.5
/** How long its edge may pass over keys and words while they fade away (ms) */
const FADING = 130
const HIGH = { small: 32, open: 54 }
/** From below by this much, and from this much of its size */
const BELOW = 26 + 2

const seen = (b) => b.o > SEEN && b.w > 0.5 && b.h > 0.5
const px = (n) => `${Math.round(n * 10) / 10} px`
const at = (f, film) => `${Math.round(f.ms - film[0].ms)} ms after it began`

/** The worst of something over the whole film, said once: [how bad, what to say] for each frame */
function worst(film, what, look) {
  let most = null
  for (const f of film) {
    const got = look(f)
    if (got && got[0] > 0 && (!most || got[0] > most[0])) most = got
  }
  return most ? [{ what, text: most[1] }] : []
}

/** `goes`: opens, closes, turns (either way, more than once), changes (other words), comes, goes.
    `ends`: small, open or gone */
export function judgeMove(film, place, { goes, ends }) {
  const { foot, middle, small, open } = place
  const travels = goes === 'comes' || goes === 'goes'
  const lowest = travels ? foot + BELOW : foot
  const shapes = (f) => f.shapes.filter(seen)
  const problems = []

  problems.push(
    ...worst(film, 'two at once', (f) => shapes(f).length > 1 && [shapes(f).length, `${shapes(f).length} pop-ups, ${at(f, film)}`]),
    ...worst(film, 'lower edge', (f) => {
      const off = Math.max(0, ...shapes(f).map((s) => Math.max(foot - (s.y + s.h), s.y + s.h - lowest)))
      return off > STEADY && [off, `off by ${px(off)}, ${at(f, film)}`]
    }),
    ...worst(film, 'middle', (f) => {
      const off = Math.max(0, ...shapes(f).map((s) => Math.abs(s.x + s.w / 2 - middle)))
      return off > STEADY && [off, `off by ${px(off)}, ${at(f, film)}`]
    }),
    ...worst(film, 'too large', (f) => {
      const over = Math.max(0, ...shapes(f).map((s) => Math.max(s.w - Math.max(small, open), s.h - HIGH.open)))
      return over > STEADY && [over, `${px(over)} more than its size, ${at(f, film)}`]
    }),
  )

  // It grows, it doesn't jump: no faster than its spring at its fastest. (What a frame shows was worked out
  // up to a frame before it, so on a busy computer the time that counts is that of the last two)
  const gains = Math.abs(open - small)
  problems.push(
    ...worst(film.slice(1), 'jump', (f) => {
      const i = film.indexOf(f)
      const before = film[i - 1]
      const [a, b] = [before, f].map((x) => shapes(x)[0])
      if (!a || !b) return
      const by = Math.abs(b.w - a.w)
      const most = gains * 0.012 * Math.max(f.ms - film[Math.max(i - 2, 0)].ms, 34) + 3
      return by > most && [by - most, `${px(by)} wider or narrower in one frame of ${Math.round(f.ms - before.ms)} ms, ${at(f, film)}`]
    }),
  )

  // Nothing runs into anything else. (Old words and new ones trade places where they are)
  problems.push(
    ...worst(film, 'overlap', (f) => {
      const there = f.pieces.filter(seen)
      for (const [i, a] of there.entries())
        for (const b of there.slice(i + 1)) {
          if (a.kind === b.kind && (a.kind !== 'keys' || goes === 'changes')) continue
          const w = Math.min(a.x + a.w, b.x + b.w) - Math.max(a.x, b.x)
          const h = Math.min(a.y + a.h, b.y + b.h) - Math.max(a.y, b.y)
          if (w > 1 && h > 1) return [Math.min(w, h), `${a.name} and ${b.name} by ${px(w)}, ${at(f, film)}`]
        }
    }),
  )

  // No word leaves the shape. What comes only shows once there's room for all of it; what goes may be
  // passed by the edge while it fades, for a moment, and where the shape hides what's beyond it
  let passed = 0
  const beyond = []
  for (const [i, f] of film.entries()) {
    const s = shapes(f)[0]
    if (!s) continue
    const out = f.pieces.filter((p) => seen(p) && Math.max(s.x - p.x, p.x + p.w - s.x - s.w, s.y - p.y, p.y + p.h - s.y - s.h) > 0.5)
    if (!out.length) continue
    const fades = out.every((p) => (goes === 'changes' || (p.kind !== 'title' && p.kind !== 'icon')) && !(film[i - 1]?.pieces.find((q) => q.name === p.name)?.o < p.o))
    passed += i ? Math.min(f.ms - film[i - 1].ms, 34) : 0
    if (!s.clips || goes === 'opens' || !fades || passed > FADING) beyond.push(`${out[0].name} is ${s.clips ? 'cut by' : 'outside'} its edge, ${at(f, film)}`)
  }
  if (beyond.length) problems.push({ what: 'cut off', text: `${beyond[0]} (${beyond.length} frames)` })

  const last = film.at(-1)
  const rest = shapes(last)[0]
  const wrong = []
  if (ends === 'gone') {
    if (rest) wrong.push('it’s still there')
  } else if (!rest) wrong.push('it isn’t there')
  else {
    const [w, h] = [ends === 'open' ? open : small, HIGH[ends]]
    if (Math.abs(rest.w - w) > 0.5 || Math.abs(rest.h - h) > 0.5) wrong.push(`it’s ${px(rest.w)} wide and ${px(rest.h)} high, not ${w} and ${h}`)
    if (rest.o < 0.99) wrong.push(`only ${Math.round(rest.o * 100)} % of it shows`)
    for (const p of last.pieces) {
      const shows = ends === 'open' || p.kind === 'icon' || p.kind === 'title'
      if (shows && p.o < 0.99) wrong.push(`${p.name} isn’t all there`)
      if (!shows && p.o > 0.01) wrong.push(`${p.name} is still there`)
    }
  }
  if (wrong.length) problems.push({ what: 'the end', text: wrong.join('; ') })
  return problems
}

/** Standing still, small or open (`is`): as wide as it said, as its words need, and as it may be */
export function judgeRest(frame, { is, small, open, max }) {
  const s = frame.shapes.filter(seen)[0]
  if (!s) return [{ what: 'the end', text: 'it isn’t there' }]
  const problems = []
  const said = is === 'open' ? open : small
  if (Math.abs(s.w - said) > 0.05 || said % 2) problems.push({ what: 'not as said', text: `it said ${said} px (${is}), and is ${px(s.w)}` })
  if (s.w > max) problems.push({ what: 'too wide', text: `${px(s.w)} (${is}), and ${max} is the most` })
  const pieces = frame.pieces.filter(seen)
  const right = (...kinds) => Math.max(...pieces.filter((p) => kinds.includes(p.kind)).map((p) => p.x + p.w))
  const words = right('title', 'line')
  const keys = pieces.filter((p) => p.kind === 'keys')
  const between = (name, got, [least, most]) => (got < least || got > most) && problems.push({ what: 'its words', text: `${px(got)} ${name} (${is}): ${least} to ${most} would be as wide as its words` })
  // As in ref 11, and up to 2 px more so that its width is even
  if (is === 'small') between('from the title to its edge', s.x + s.w - words, [12.5, 17])
  else if (!keys.length) between('from the words to its edge', s.x + s.w - words, [15, 20])
  else {
    between('from the words to the keys', Math.min(...keys.map((k) => k.x)) - words, [14, 19])
    between('from the keys to its edge', s.x + s.w - right('keys'), [10, 13])
  }
  return problems
}

/** With reduced motion: it's small or it's open, always in its place, and only fades */
export function judgeCalm(film, { foot, middle, small, open }) {
  return worst(film, 'moves', (f) => {
    for (const s of f.shapes.filter(seen)) {
      const size = ['small', 'open'].some((is) => Math.abs(s.w - (is === 'open' ? open : small)) < 0.5 && Math.abs(s.h - HIGH[is]) < 0.5)
      const off = Math.max(Math.abs(s.y + s.h - foot), Math.abs(s.x + s.w / 2 - middle))
      if (!size || off > STEADY) return [1 + off, `${px(s.w)} × ${px(s.h)}, its lower edge at ${px(s.y + s.h)}, ${at(f, film)}`]
    }
  })
}
