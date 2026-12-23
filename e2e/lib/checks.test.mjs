/* A known fault may fail its check until it's fixed; from then on it may not stay on the list
   (Mission 11 §1.1). */
import { describe, expect, it } from 'vitest'
import { Checks } from './checks.mjs'

const fault = { check: 'Copy', section: '§4.2', says: /isn’t in History/, why: 'looks in the wrong list' }
const passes = async () => {}
const fails = (why) => async () => {
  throw new Error(why)
}
const run = async (expected, ...checks) => {
  const all = new Checks({ expected, os: 'win32', print: () => {} })
  for (const [title, fn] of checks) await all.check(title, fn)
  return all
}

describe('checks', () => {
  it('one that fails doesn’t stop the next, and fails the run', async () => {
    const all = await run([], ['Copy', fails('no')], ['Done', passes])
    expect(all.results.map((r) => [r.title, r.is])).toEqual([['Copy', 'failed'], ['Done', 'ok']])
    expect(all.problems()).toEqual(['Copy: no'])
  })

  it('a known fault fails as expected, and that’s no problem', async () => {
    const all = await run([fault], ['Copy', fails('it said: That isn’t in History any more.')])
    expect(all.results[0]).toMatchObject({ is: 'expected', section: '§4.2' })
    expect(all.problems()).toEqual([])
  })

  it('a known fault that’s gone fails the run until it’s off the list', async () => {
    expect((await run([fault], ['Copy', passes])).problems()).toEqual(['Copy works now (§4.2): take it off the list in e2e/expected.mjs'])
  })

  it('another failure in the same place isn’t the known one', async () => {
    expect((await run([fault], ['Copy', fails('the window is gone')])).problems()).toEqual(['Copy: the window is gone'])
  })

  it('a known fault on another system doesn’t count here', async () => {
    const elsewhere = { ...fault, on: ['darwin'] }
    expect((await run([elsewhere], ['Copy', fails('it isn’t in History')])).problems()).toEqual(['Copy: it isn’t in History'])
    expect((await run([elsewhere], ['Copy', passes])).problems()).toEqual([])
  })

  it('a known fault whose check never ran is a problem: nobody looked', async () => {
    expect((await run([fault], ['Done', passes])).problems()).toEqual(['“Copy” (§4.2) is on the list in e2e/expected.mjs, but no such check ran'])
  })

  it('what’s worth knowing and no fault stands in the report, and fails nothing', async () => {
    const all = await run([], ['Show', async () => {}])
    all.note('File Explorer selected nothing the first time')
    expect(all.notes).toEqual(['File Explorer selected nothing the first time'])
    expect(all.problems()).toEqual([])
  })
})

it('knows which check is on', async () => {
  const c = new Checks({ print: () => {} })
  let during
  await c.check('the first', async () => (during = c.now))
  expect([during, c.now]).toEqual(['the first', null])
})

it('a fault that depends on the moment may pass, and is still one when it fails for its reason only', async () => {
  const run = async (fails) => {
    const c = new Checks({ expected: [{ check: 'It stays', section: '§7.1', says: /gone at once/, why: 'x', sometimes: true }], print: () => {} })
    await c.check('It stays', async () => {
      if (fails) throw new Error(fails)
    })
    return [c.results[0].is, c.problems().length]
  }
  expect(await run()).toEqual(['ok', 0])
  expect(await run('it was gone at once')).toEqual(['expected', 0])
  expect(await run('it never came')).toEqual(['failed', 1])
})
