/* What Ithmo costs while it does nothing (Mission 11 §12.5), as a table: what's over the budget has to stand out. */
import { expect, it } from 'vitest'
import { cost, table } from './idle.mjs'

const measured = (more) => ({
  commit: '6163141',
  seconds: 600,
  processes: [
    { what: 'Ithmo', seconds: 1.2 },
    { what: 'msedgewebview2', seconds: 0.6 },
    { what: 'msedgewebview2', seconds: 0.3 },
  ],
  messages: { minutes: [12, 11, 12, 12, 12, 12, 12, 12, 12, 12], bytes: 4200 },
  data: {},
  page: { 'EBWebView/Default/Preferences': 2 },
  log: [],
  ...more,
})

it('counts processor time as a share of one core, Ithmo alone and with what it started', () => {
  const c = cost(measured())
  expect([c.own, c.all]).toEqual([0.2, 0.35])
  expect(c.messages).toBe(11.9)
  expect(c.over).toEqual([])
})

it('says what’s over the budget: half a percent, twelve messages a minute, anything written in its own folder', () => {
  const c = cost(measured({ processes: [{ what: 'Ithmo', seconds: 3.1 }], messages: { minutes: Array(10).fill(62), bytes: 50_000 }, data: { 'window.json': 1 } }))
  expect(c.over).toEqual(['all', 'messages', 'data'])
})

it('puts before and after side by side, and marks what’s over', () => {
  const after = measured({ commit: 'ad5d17d', log: ['20:01 a line'] })
  const before = measured({ messages: { minutes: Array(10).fill(62), bytes: 50_000 }, data: { 'instance.json': 600 } })
  const text = table('Windows', before, after)
  expect(text).toContain('| before (`6163141`) | after (`ad5d17d`) |')
  expect(text).toContain('| Messages between the two computers, a minute | **62** | 11.9 | 12 |')
  expect(text).toContain('| Written in its own data folder | **instance.json (600 times)** | nothing | nothing |')
  expect(text).toContain('| Lines in its log | none | 1 | a rare one |')
  expect(text).toContain('| Processor time with the 2 processes it started | 0.35 % | 0.35 % | under 0.5 % |')
})
