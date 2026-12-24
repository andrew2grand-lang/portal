/* A refusal is said in the core's own words; what's technical isn't shown (Mission 11 §2.7) */
import { readFileSync, readdirSync } from 'node:fs'
import { describe, expect, it } from 'vitest'
import { forPerson } from './errors'

describe('forPerson', () => {
  it('lets the core’s sentences through', () => {
    for (const s of ['“moved away.txt” still isn’t there.', 'Studio isn’t reachable right now.', 'Couldn’t fix it: it was blocked. Try again, or reinstall Ithmo.', '3 of them are gone.']) expect(forPerson(s)).toBe(s)
  })
  it('and the one that begins with a small letter, because the system’s name does', () => {
    const blocked = 'macOS is blocking Ithmo from your network. Turn Ithmo on in System Settings → Privacy & Security → Local Network, or press Type its address on the other computer to reach this Mac instead.'
    expect(readFileSync('crates/portal-core/src/node/mod.rs', 'utf8')).toContain('"macOS is blocking {APP_NAME} from your network.')
    expect(forPerson(blocked)).toBe(blocked)
    expect(forPerson('macos said no.')).toBeUndefined()
  })
  it('keeps the system’s words for Details', () => {
    for (const s of [
      'No such file or directory (os error 2)',
      'Couldn’t save it: Access is denied. (os error 5).',
      'invalid args `patch` for command `portal_save_settings`: missing field `clearReceiveNote`',
      'the saved state is missing',
      'TypeError: x is not a function.',
      '',
    ])
      expect(forPerson(s)).toBeUndefined()
    expect(forPerson(new Error('boom'))).toBeUndefined()
    expect(forPerson(undefined)).toBeUndefined()
  })

  /** Every refusal in the core that starts like a sentence is one to its end, or nobody would see it */
  it('knows every refusal the core and the app have', () => {
    const all = ['crates/portal-core/src/node/', 'src-tauri/src/'].flatMap((dir) => readdirSync(dir).map((f) => dir + f))
    const refusals = all.filter((f) => f.endsWith('.rs')).flatMap((f) =>
      [...readFileSync(f, 'utf8').matchAll(/Err\((?:format!\()?"((?:[^"\\]|\\.)*)"/g)].map((m) => ({ f, said: m[1].replace(/\{[^}]*\}/g, 'X') })),
    )
    expect(refusals.length).toBeGreaterThan(40)
    const meant = refusals.filter((r) => /^[“‘\p{Lu}]/u.test(r.said))
    expect(meant.filter((r) => !forPerson(r.said))).toEqual([])
  })
})
