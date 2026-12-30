// The real built app, key by key, with a second real computer (Mission 11 §1.1). Its window is
// walked through as a person does: every key that's on screen is pressed with the mouse where a
// person would press it, and what it should do is looked up where it happens: in the core, in the
// files that arrived, on the system's clipboard, in File Explorer or Finder, on the other
// computer. At the end, a key that was on screen and never checked fails the run.
//
//   node e2e/smoke.mjs <the built app> <the second computer: target/debug/examples/peer>
//
// Windows and Linux: with tauri-driver running. macOS: the app built with the feature e2e-remote.
//
//   walk/         what's done, screen by screen (what later parts of the mission bring has its place
//                 there already: look for "comes here")
//   lib/          how: the page, the other computers, the system, the books
//   expected.mjs  faults that are known, and keys that aren't pressed, with the reasons
//
// Writes e2e-results.json, and pictures of what failed into e2e-shots/.
//
// Only on GitHub's computers: it changes Ithmo's real settings, the clipboard and Open at login
// (CLAUDE.md, "This Mac": never on someone's own).
import { writeFileSync } from 'node:fs'
import { exceptions, expected } from './expected.mjs'
import { log } from './lib/app.mjs'
import { Trip } from './lib/trip.mjs'
import { sleep } from './lib/wait.mjs'
import { away, crashing } from './walk/away.mjs'
import { clipboard } from './walk/clipboard.mjs'
import { details, help } from './walk/help.mjs'
import { history, recent } from './walk/history.mjs'
import { receiving } from './walk/receiving.mjs'
import { report } from './walk/report.mjs'
import { adding, finishing, listed, sending, sendList, turnedDown } from './walk/sending.mjs'
import { settings } from './walk/settings.mjs'
import { popup } from './walk/popup.mjs'
import { goodbye, guessing, ignoring, knocking, meeting, parting, several, stranger, versions } from './walk/several.mjs'
import { shelf } from './walk/shelf.mjs'
import { menu, small } from './walk/small.mjs'
import { looking, pairing, tips, welcome } from './walk/start.mjs'
import { firstDelivery, many, takenAndGone } from './walk/where.mjs'
import { appearing, closing, losing, quitting, remembered, tray } from './walk/window.mjs'

if (process.env.GITHUB_ACTIONS !== 'true') {
  console.error('e2e/smoke.mjs runs only on GitHub Actions (it changes Ithmo’s settings, the clipboard and Open at login)')
  process.exit(2)
}
const [app, peerProgram] = process.argv.slice(2)
if (!app || !peerProgram) {
  console.error('usage: node e2e/smoke.mjs <app> <peer>')
  process.exit(2)
}

/** The walk, in the order a person would come by. (Between `guessing` and `meeting` ten minutes have
    to pass, and one between `meeting` and `knocking`: several.mjs says why.) */
const parts = {
  ...{ welcome, looking, pairing, guessing, tips },
  ...{ sendList, sending, turnedDown, adding, listed, finishing },
  // (nothing may have arrived before `firstDelivery`)
  ...{ firstDelivery, receiving, many, takenAndGone, away },
  // (`history` takes off what `recent` has sent: on its own it finds nothing)
  ...{ recent, history, shelf, clipboard },
  ...{ tray, appearing, small, menu, popup },
  ...{ meeting, help, details, report, knocking, settings, stranger, several },
  ...{ parting, crashing, ignoring, remembered, closing, losing, versions, goodbye, quitting },
}

async function walk(t) {
  await t.begin()
  await t.page.invoke('portal_save_settings', { patch: { receiveDir: t.received } })
  t.studio = await t.computer('Studio')
  for (const [name, part] of Object.entries(parts)) {
    if (only?.length && !only.includes(name)) continue
    console.log(`\n— ${name}`)
    try {
      await part(t)
    } catch (e) {
      // (a part that can't go on doesn't take the others with it, once there's a paired computer)
      if (!t.paired) throw e
      broken.push(`“${name}” ended early: ${e.stack}`)
      console.log(`✗ ended early: ${e.message}`)
      await t.picture(`${name} ended early`)
      // (nobody goes on typing in the other program: it once typed into Ithmo in every part after this one)
      for (const desk of t.desks ?? []) await desk.close().catch(() => {})
    }
  }
}

/** `E2E_ONLY="welcome looking pairing popup"`: only these parts, while something is being tried. (Then
    the books aren't complete, and the run says so) */
const only = process.env.E2E_ONLY?.split(/\s+/).filter(Boolean)
if (only?.length) console.log(`only these parts: ${only.join(', ')}`)

/** Where it hangs, the results still get written */
const LONGEST = 50 * 60_000
const began = Date.now()
const broken = []
const t = new Trip({ app, peerProgram, pictures: 'e2e-shots', expected })
try {
  await Promise.race([walk(t), sleep(LONGEST).then(() => Promise.reject(new Error(`it wasn’t through after ${LONGEST / 60_000} minutes`)))])
} catch (e) {
  broken.push(`the walk ended early: ${e.stack}`)
  await t.picture('Where the walk ended')
} finally {
  await t.end()
}

/** What Ithmo wrote down itself: an error or a crash that nothing on screen showed (Mission 12, item 44:
    the owner's PC had one error 1,112 times in three days, behind a window that stayed black) */
const own = new Map()
for (const line of log().split(/\r?\n/)) {
  const what = / (?:ERROR) (.+)/.exec(line)?.[1] ?? /panicked at .+/.exec(line)?.[0]
  if (!what) continue
  const kind = what.replace(/\d+/g, 'N')
  own.set(kind, { what: own.get(kind)?.what ?? what, times: (own.get(kind)?.times ?? 0) + 1 })
}

const books = t.ledger.verdict(exceptions)
const problems = [
  ...broken,
  ...t.checks.problems(),
  ...[...own.values()].map(({ what, times }) => `Ithmo’s own log has an error (${times}×): ${what.slice(0, 400)}`),
  ...books.unchecked.map((k) => `nobody pressed “${k.key}” (seen on “${k.where}”): it needs a check, or a line with the reason in e2e/expected.mjs`),
  ...books.covered.map((k) => `“${k.key}” can’t be reached on “${k.where}”: ${k.by} is on top of it`),
  ...books.pretenders.map((p) => `${p.what} on “${p.where}” looks like a key and is none`),
  ...books.idle.map((e) => `the exception for “${e.key}” in e2e/expected.mjs isn’t needed: ${e.but}`),
]
const { results } = t.checks
const count = (is) => results.filter((r) => r.is === is).length
const { notes } = t.checks
const seconds = Math.round((Date.now() - began) / 1000)
writeFileSync('e2e-results.json', JSON.stringify({ system: process.platform, seconds, problems, results, notes, ...books }, null, 2))

console.log(`\nKeys pressed, and what was looked at (${Object.keys(books.keys).length}):`)
for (const [key, what] of Object.entries(books.keys)) console.log(`  ${key}: ${what.join('; ')}`)
if (books.vain.length) console.log(`\nPressed, and what it should do didn’t happen (see the checks that failed):\n${books.vain.map((key) => `  ${key}`).join('\n')}`)
console.log(`\nKeys not pressed, and why (${books.exceptions.length}):`)
for (const e of books.exceptions) console.log(`  ${e.key}: ${e.why}`)
if (books.slips.length) console.log(`\nMoved away just as the mouse came, and pressed once more:\n${books.slips.map((s) => `  ${s.key}: ${s.got} got the press`).join('\n')}`)
if (notes.length) console.log(`\nWorth knowing:\n${notes.map((n) => `  ${n}`).join('\n')}`)
console.log(`\n${count('ok')} checks passed, ${count('expected')} failed as expected, ${count('failed') + count('works now')} need a look. ${seconds} s.`)
if (problems.length) console.log(`\nWhat’s wrong (${problems.length}):\n${problems.map((p) => `  ✗ ${p.replaceAll('\n', '\n      ')}`).join('\n')}`)
process.exit(problems.length ? 1 : 0)
