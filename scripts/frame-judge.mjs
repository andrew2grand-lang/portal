// One thing on screen at a time, always in one place (Mission 11 §1.4): what a recording of the
// window, frame by frame, says about one change. frames.mjs records (and holds the cases); this
// only judges, so the rules can be tried on made-up recordings (frame-judge.test.ts).
//
// A recording: { times: [ms of each frame], things: [{ kind, name, say, groups, track }] }, where a
// thing's track holds [frame, x, y, width, height, opacity] each time one of them changed (opacity 0:
// it isn't there). A step: { say, from, to } in frames, and what's special about it:
//   stays    it should stay on the screen it began on, the same one, not a new copy of it
//   via      part of the name of a screen it does go through (an instant transfer's moment)
//   expects  { kind, name }: this has to be there at the end; gone: this mustn't be
//   mayMove  the groups of things that may move in it, because the brief asks for it

/** One cross-fade: for this long the old and the new one may both be there (ms) */
export const CROSS_FADE = 250
/** "A few per cent": what's fainter than this nobody sees */
export const SEEN = 0.05
/** Less than this is no move (px) */
const STILL = 1
/** What comes may rise into its place, by this much (px). Only what has a place of its own is held
    to it (a note, a notice, the foot's message): what stands in the window is pushed down by what
    comes above it */
const RISE = 12
const OWN_PLACE = ['note', 'notice', 'message']
/** A frame counts for at most this long (ms): on a busy computer one can take half a second, and
    what's judged is the animation, not the computer */
const LONGEST_FRAME = 50

const seen = (e) => !!e && e[5] > SEEN && e[3] > 0 && e[4] > 0
const place = (e) => `x ${Math.round(e[1])}, ${Math.round(e[3])} wide`
/** The height it stands at: a note floats over the window's foot and stands on its lower edge, so one with more to
    say grows upwards; everything else hangs from its upper one */
const level = (e, kind) => (kind === 'note' ? e[2] + e[4] : e[2])
/** By how much two places differ (px), above what's allowed */
const apart = (a, b, kind) =>
  Math.max(Math.abs(a[1] - b[1]) - STILL, Math.abs(a[3] - b[3]) - STILL, OWN_PLACE.includes(kind) ? Math.abs(level(a, kind) - level(b, kind)) - RISE : 0)

/** What a thing was from frame `from` to `to`: [{ at, until, e }], one per change */
function spans(thing, from, to) {
  const out = []
  thing.track.forEach((e, i) => {
    const until = (thing.track[i + 1]?.[0] ?? Infinity) - 1
    if (until < from || e[0] > to) return
    out.push({ at: Math.max(e[0], from), until: Math.min(until, to), e })
  })
  return out
}

/** How long two things were both to be seen, in one go (ms) */
function together(a, b, times) {
  const frames = new Set()
  for (const s of a) if (seen(s.e)) for (let f = s.at; f <= s.until; f++) frames.add(f)
  let longest = 0
  let ms = 0
  let last = -2
  for (const s of b) {
    if (!seen(s.e)) continue
    for (let f = s.at; f <= s.until; f++) {
      if (!frames.has(f)) continue
      ms = f === last + 1 ? ms + Math.min(times[f] - times[f - 1], LONGEST_FRAME) : 0
      last = f
      longest = Math.max(longest, ms)
    }
  }
  return longest
}

/** What one step did wrong: [{ what, text }], empty when all is well */
export function judge({ times, things }, step) {
  const { from, to, stays, via, expects, gone, mayMove = [] } = step
  const problems = []
  const say = (what, text) => problems.push({ what, text: `${step.say}: ${text}` })
  const all = things.map((thing) => {
    const all = spans(thing, from, to)
    const first = all.find((s) => s.at === from)?.e
    const last = all.find((s) => s.until === to)?.e
    return { thing, spans: all, visible: all.some((s) => seen(s.e)), before: seen(first) ? first : null, after: seen(last) ? last : null }
  })
  const visible = all.filter((t) => t.visible)
  const of = (kind) => visible.filter((t) => t.thing.kind === kind)

  // Two screens, notes, notices or messages, for longer than one cross-fade
  for (const kind of ['screen', ...OWN_PLACE]) {
    const list = of(kind)
    list.forEach((a, i) => {
      for (const b of list.slice(i + 1)) {
        const ms = together(a.spans, b.spans, times)
        if (ms > CROSS_FADE) say('two at once', `“${a.thing.name}” and “${b.thing.name}” were both there for ${Math.round(ms)} ms (a cross-fade is ${CROSS_FADE})`)
      }
    })
  }

  // Through a screen that's neither the first nor the last (or off the one it should stay on)
  const screens = of('screen')
  const start = screens.filter((t) => t.before)
  const end = screens.filter((t) => t.after)
  const list = (l) => l.map((t) => `“${t.thing.name}”`).join(' and ') || 'nothing'
  if (stays) {
    const others = screens.filter((t) => !start.includes(t))
    const same = (t) => start.some((s) => s.thing.name === t.thing.name)
    if (others.length) say('other screen', `it should have stayed on ${list(start)}, but ${others.map((t) => `“${t.thing.name}”${same(t) ? ' again, a new copy of it,' : ''}`).join(', then ')} came`)
  } else {
    const between = screens.filter((t) => !t.before && !t.after && !(via && t.thing.name.includes(via)))
    if (between.length) say('third screen', `from ${list(start)} to ${list(end)} it went through ${between.map((t) => `“${t.thing.name}”`).join(', then ')}`)
  }

  // Something changed its place or its width: held against where it rests before and after, not
  // against the frame before, so a slow slide counts as much as a jump
  const moved = new Map()
  for (const t of visible) {
    const { kind } = t.thing
    if (t.thing.groups?.some((g) => mayMove.includes(g))) continue
    let rests = [t.before, t.after].filter(Boolean)
    if (!rests.length) {
      const long = (s) => times[s.until] - times[s.at]
      rests = [t.spans.filter((s) => seen(s.e)).reduce((a, b) => (long(b) > long(a) ? b : a)).e]
    }
    const rest = rests.at(-1)
    let worst = rests.length > 1 && apart(rests[0], rest, kind) > 0 ? rests[0] : null
    for (const { e } of t.spans) {
      if (!seen(e) || rests.some((r) => apart(e, r, kind) <= 0)) continue
      if (!worst || apart(e, rest, kind) > apart(worst, rest, kind)) worst = e
    }
    if (!worst) continue
    const lower = Math.round(level(worst, kind) - level(rest, kind))
    const high = OWN_PLACE.includes(kind) && Math.abs(lower) > RISE ? `, ${Math.abs(lower)} px ${lower > 0 ? 'lower' : 'higher'}` : ''
    if (!moved.has(kind)) moved.set(kind, [])
    moved.get(kind).push(`${t.thing.say} was at ${place(worst)}${high}, and rests at ${place(rest)}`)
  }
  for (const [kind, texts] of moved) say(`${kind} moved`, `${texts[0]}${texts.length > 1 ? ` (and ${texts.length - 1} more moved)` : ''}`)

  const named = (want) => all.find((t) => t.thing.kind === want.kind && t.thing.name === want.name && t.after)
  if (expects && !named(expects)) say('missing', `the ${expects.kind} “${expects.name}” never came`)
  if (gone && named(gone)) say('still there', `the ${gone.kind} “${gone.name}” didn’t go`)
  return problems
}

/** The longest time between two frames of the steps judged (ms): what's shorter can't have been
    missed. A recording: { times, steps: [{ from, to }] } */
export function longestGap({ times, steps }) {
  let longest = 0
  for (const { from, to } of steps) for (let f = from + 1; f <= to; f++) longest = Math.max(longest, times[f] - times[f - 1])
  return longest
}
