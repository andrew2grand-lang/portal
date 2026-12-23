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
//   what   which of the check's promises is broken (the word before the colon in what it prints);
//          a list of them when one cause shows in more than one way: true while any of them does
//   when   only there: { engine: 'webkit' | 'chromium', os, theme, size, … }
// A list of cases, or of values in `when`, is short for one line each. `case: '*'` is one line for
// what's wrong in every case: it comes off when none has it any more (some still do? name those).

/** @type {{ check: string, case: string | string[], what?: string | string[], when?: Record<string, string | string[]>, why: string, section: string }[]} */
export const KNOWN = [
  /* ---- frames.mjs ---- */
  {
    check: 'frames',
    case: ['add-while-sending', 'add-while-reconnecting', 'add-while-paused'],
    what: 'other screen',
    why: 'files added during a send put the send list in its place, and wait there for another Send',
    section: '§3.2',
  },
  {
    check: 'frames',
    case: 'second-joins-added',
    what: 'third screen',
    why: 'files added during a send go through the send list before the list of transfers comes',
    section: '§3.2',
  },
  {
    check: 'frames',
    case: ['drop-reconnecting', 'drop-looking', 'drop-asleep', 'drop-offline', 'drop-receiving', 'drop-blip'],
    what: 'other screen',
    why: 'a screen is known by its transfer and its phase, so a drop takes the Sending screen down and puts another one up, and the return does it again',
    section: '§3.1',
  },
  {
    check: 'frames',
    case: 'next-starts',
    what: ['other screen', 'orb moved'],
    why: 'one transfer ends and the next to the same computer starts: three screens for one send (Sending, Waiting for … to accept, Sending), and the one that’s leaving shows the next one’s “0 %” and “0 B” while it fades, so its orb jumps too',
    section: '§3.1',
  },
  {
    check: 'frames',
    case: ['drop-reconnecting', 'drop-looking', 'drop-asleep', 'drop-receiving', 'drop-blip'],
    what: 'tile moved',
    why: 'the connected computers come first (order() in buildWorld.ts), so the tiles at the top trade places when one drops, and again when it’s back',
    section: '§2.8',
  },
  {
    check: 'frames',
    case: ['offer-accept', 'instant'],
    what: 'orb moved',
    why: 'the orb stands right behind the words before it, so it jumps when “Receiving…” becomes “0 %”, and again with each digit',
    section: '§3.3',
  },
  {
    check: 'frames',
    case: 'first-tip',
    what: 'missing',
    why: 'with nothing sent yet the Add keys sit where the tip floats, so it keeps being put off (keysUnderNote)',
    section: '§8.1',
  },
  {
    check: 'frames',
    case: 'tip-put-away',
    what: 'still there',
    why: 'any news from the core starts a note’s clock and its half second of grace again (onClose is a new function each time the window is drawn: BottomNote), so a press soon after is ignored, and 8 seconds can last much longer',
    section: '§8.1',
  },
  {
    check: 'frames',
    case: ['tip-replaced', 'note-over-tip'],
    what: 'note moved',
    why: 'the old note and the new one stand side by side in one row for a moment: both slide and stretch (BottomNote)',
    section: '§8.1',
  },
  {
    check: 'frames',
    case: 'asks-in-turn',
    what: 'notice moved',
    why: 'the next question comes in under the answered one and jumps up when that one is gone (ClipSyncAsk): the same pattern as the tips',
    section: '§8.1',
  },

  /* ---- ready-grid.mjs ---- */
  {
    check: 'ready-grid',
    case: ['the first arrow key shows a ring, without a click', '…and arrows, Home and End move it', 'the first arrow key after items were added shows a ring'],
    why: 'the keys work once a tile has the focus, and nothing gives it one: somebody has to click a tile first',
    section: '§5.3',
  },
  {
    check: 'ready-grid',
    case: '…also in a browser that doesn’t show the focus then',
    why: 'the ring is drawn with :focus-visible only, and a WebKit with bug 260637 doesn’t say that after a click: no ring on such a Mac',
    section: '§5.3',
  },
  {
    check: 'ready-grid',
    case: 'while keys are used the × under the pointer is hidden',
    why: 'the × shows wherever the pointer lies, keys or not: two tiles show one',
    section: '§5.3',
  },
  {
    check: 'ready-grid',
    case: 'a screen reader hears what went, and how many are left',
    why: 'an item goes without a word: nothing on screen tells a screen reader',
    section: '§5.3',
  },
  {
    check: 'ready-grid',
    case: ['Page Down moves the ring by more than a row, and it stays in view', 'Page Up brings it back'],
    why: 'the grid doesn’t know these keys: the list scrolls away and the ring stays where it was',
    section: '§5.3',
  },

  /* ---- overlap.mjs ---- */
  {
    check: 'overlap',
    case: 'online-nothing-yet',
    what: 'hole',
    why: 'the drop area stops at 320 px (Stage.module.css), and with nothing sent or received yet there’s no Recent under it to take the rest of a tall window',
    section: '§9',
  },
  {
    check: 'overlap',
    case: ['sending', 'sending-open', 'send-more-one', 'next', 'receiving', 'offer-out', 'stalled', 'cancel-ask'],
    what: 'hole',
    why: 'a send’s open list is as high as its rows, not as the room there is: a tall window is empty under it (and in a wide and short one the words hang on the left, with the middle empty beside them)',
    section: '§9',
  },
  {
    check: 'overlap',
    case: ['done-in', 'done-in-folder', 'done-in-pdf', 'done-in-photo', 'done-in-portrait', 'done-in-three', 'done-in-word', 'done-out', 'done-out-photo', 'done-out-three'],
    what: 'hole',
    why: 'Received and Sent stand at the top, and the rest is empty down to the keys: the picture and its words belong in the middle of the free space',
    section: '§9',
  },
  {
    check: 'overlap',
    case: 'done-which',
    what: 'hole',
    when: { os: 'mac' },
    why: 'the same, with the list of what was left out open (on Windows it’s longer: some names had to be changed there)',
    section: '§9',
  },
  {
    check: 'overlap',
    case: 'pairing-paired',
    what: 'hole',
    why: '“Paired with …” stands at the top with the rest empty under it, while the pairing screens before it stand in the middle',
    section: '§9',
  },
  {
    check: 'overlap',
    case: '*',
    what: 'outside the column',
    why: 'in a wide window everything goes from one edge to the other: there’s no column of 720 px in the card’s middle yet',
    section: '§9',
  },
  {
    check: 'overlap',
    case: ['note-private', 'note-private-ready', 'note-private-sending'],
    what: 'note over a key',
    why: '“Not shared” never looks at what’s under it (PrivateCopyNote), as the tips do: it lies over Add files and Add folder, over Clear and Send, and over Cancel and Pause',
    section: '§8.1',
  },
]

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
 * line whose case was renamed or misspelt is noticed: it could never come off. `picked`: only some
 * cases are run, picked by hand (--only), which says nothing about a line for every case.
 * @param {string} check
 * @param {{ known?: typeof KNOWN, cases?: string[], picked?: boolean, log?: (line: string) => void, verbose?: boolean }} [options]
 */
export function ledger(check, { known = KNOWN, cases, picked = false, log = console.log, verbose = false } = {}) {
  const lines = spread(known)
    .filter((k) => k.check === check)
    .map((k) => ({ ...k, ran: 0, passed: 0, failed: 0, first: '' }))
  const names = new Set(cases)
  const covers = (k, p) => !k.what || [k.what].flat().includes(p.what)
  const at = (where) => Object.values(where).filter((v) => v !== '' && v !== undefined).join(' · ')
  const say = (p) => (p.what ? `${p.what}: ${p.text}` : p.text)
  let runs = 0
  let failed = 0

  return {
    /** One case, run once. `where`: { engine, os, theme, size, … }; `problems`: [{ what, text }], empty when all is well.
        `sure`: false when something could have been missed (a film with gaps in it): seeing nothing then proves nothing.
        Gives back what's new. */
    run(name, where = {}, problems = [], { sure = true } = {}) {
      runs++
      if (!cases) names.add(name)
      const label = [name, at(where)].filter(Boolean).join(' · ')
      const about = lines.filter((k) => (k.case === name || k.case === '*') && Object.entries(k.when).every(([key, v]) => String(where[key]) === String(v)))
      for (const k of about) {
        k.ran++
        const mine = problems.filter((p) => covers(k, p))
        if (!mine.length) {
          if (sure) k.passed++
          continue
        }
        k.failed++
        k.first ||= `${at(where)}: ${say(mine[0])}`
      }
      const fresh = problems.filter((p) => !about.some((k) => covers(k, p)))
      if (fresh.length) {
        failed++
        log(`✗ ${label}`)
        for (const p of fresh) log(`    ${say(p)}`)
      } else if (verbose) log(`${problems.length ? '~' : '✓'} ${label}`)
      return fresh
    },
    /** Says what is known and what has to come off the list; how many things fail this run (0: none) */
    done() {
      const known = lines.filter((k) => k.failed)
      const stale = lines.filter((k) => k.passed && !k.failed && !(k.case === '*' && picked))
      const unsure = lines.filter((k) => k.ran && !k.passed && !k.failed)
      const lost = lines.filter((k) => !names.has(k.case) && k.case !== '*')
      const line = (k) => [k.case === '*' ? 'every case' : k.case, [k.what ?? []].flat().join(', '), at(k.when)].filter(Boolean).join(' · ')
      if (known.length) log(`\n${known.length} known failure${known.length > 1 ? 's' : ''} (scripts/known-failures.mjs), not counted:`)
      for (const k of known) log(`~ ${k.section} ${line(k)}: ${k.why}\n    ${k.failed} of ${k.ran}; ${k.first}`)
      for (const k of unsure) log(`~ couldn’t tell this time (this computer was too slow to see every frame): ${line(k)} (${k.section})`)
      for (const k of stale) log(`✗ this works now, take it off the list (scripts/known-failures.mjs): ${line(k)} (${k.section})`)
      for (const k of lost) log(`✗ no such case any more (scripts/known-failures.mjs): ${line(k)} (${k.section})`)
      if (!runs) log('✗ nothing was run: is a name in --only misspelt?')
      const all = failed + stale.length + lost.length + (runs ? 0 : 1)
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
