/* The preview's messages are the core's: its table (crates/portal-core/src/news.rs, the test
   `every_message_says_what_the_table_says`) is read here, row by row. A row that's new or says
   something else has to come into popupMessages.ts, and with it into the pictures and the checks. */
import { readFileSync } from 'node:fs'
import { describe, expect, it } from 'vitest'
import type { CoreMessage } from '../core/bridge'
import { LONG, MESSAGES } from './popupMessages'

const rust = readFileSync('crates/portal-core/src/news.rs', 'utf8')
const table = rust.slice(rust.indexOf('fn every_message_says_what_the_table_says()'), rust.indexOf('for (news, (title, line, keys, stays)) in table'))
const rows = [...table.matchAll(/\("([^"]+)", "([^"]+)", "([^"]*)", (?:Some\(([\d_]+)\)|None)\)/g)].map(([, title, line, keys, stays]) => ({
  title,
  line,
  keys,
  stays: stays ? Number(stays.replaceAll('_', '')) : null,
}))
/** What Rust's own test puts in where the words come from elsewhere: no sentence anybody sees */
const PLACEHOLDERS = ['Too big', 'Busy', 'Full', 'Why']

const says = (m: CoreMessage) => ({ title: [m.title.name, m.title.words].filter(Boolean).join(' '), line: m.line, keys: m.keys.map((k) => k.label).join(', '), stays: m.stays })

describe('the preview’s messages', () => {
  it('reads the core’s table (so that the rest of this file means something)', () => {
    expect(rows.length).toBeGreaterThanOrEqual(15)
    expect(rows.filter((r) => PLACEHOLDERS.includes(r.line))).toHaveLength(4)
  })

  it('say what the core says: every row of its table is one of them', () => {
    const mine = Object.values(MESSAGES).map(says)
    const missing = rows.filter((r) => !mine.some((m) => m.title === r.title && m.keys === r.keys && m.stays === r.stays && (m.line === r.line || PLACEHOLDERS.includes(r.line))))
    expect(missing).toEqual([])
  })

  it('have the core’s labels on their keys, one main key at most and the last one, and no × on a question', () => {
    const labels = new Map([...rust.matchAll(/Does::(\w+) => "([^"]+)"/g)].map(([, does, label]) => [does.replace(/(?!^)[A-Z]/g, (c) => `_${c}`).toLowerCase(), label]))
    expect(labels.size).toBe(12)
    for (const [name, m] of Object.entries({ ...MESSAGES, ...LONG })) {
      for (const k of m.keys) expect(k.label, `${name}: ${k.does}`).toBe(labels.get(k.does))
      expect(m.keys.filter((k) => k.main).length, name).toBeLessThanOrEqual(1)
      expect(m.keys.findIndex((k) => k.main), name).toBeOneOf([-1, m.keys.length - 1])
      const asks = m.kind === 'wants_to_send' || m.kind === 'wants_to_pair'
      expect([m.stays === null, m.close && asks], name).toEqual([asks, false])
    }
  })

  it('show every kind and every icon', () => {
    const all = Object.values(MESSAGES)
    const names = (type: string) => [...(new RegExp(`pub enum ${type} \\{([\\s\\S]*?)\\n\\}`).exec(rust)?.[1] ?? '').matchAll(/^ {4}(\w+),$/gm)].map(([, n]) => n.replace(/(?!^)[A-Z]/g, (c) => `_${c}`).toLowerCase())
    expect([...new Set(all.map((m) => m.kind))].sort()).toEqual(names('Kind').sort())
    expect([...new Set(all.map((m) => m.icon))].sort()).toEqual(names('Icon').sort())
  })
})
