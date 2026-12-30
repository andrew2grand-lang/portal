// The preview's messages are the core's own: the same kinds, icons and keys, with the same words on
// them (crates/portal-core/src/news.rs, which has them all in one place).
import { readFileSync } from 'node:fs'
import { describe, expect, it } from 'vitest'
import { noteSamples } from './noteSamples'

const rust = readFileSync('crates/portal-core/src/news.rs', 'utf8')
const code = rust.slice(0, rust.indexOf('#[cfg(test)]'))
const snake = (s: string) => s.replace(/(?!^)[A-Z]/g, (c) => `_${c}`).toLowerCase()
/** An enum's names, as they travel */
const names = (what: string) => [...(new RegExp(`pub enum ${what} \\{([^}]*)\\}`).exec(code)?.[1] ?? '').matchAll(/^ {4}([A-Z]\w+),/gm)].map((m) => snake(m[1]))
const labels = new Map([...code.matchAll(/Does::(\w+) => "([^"]+)"/g)].map((m) => [snake(m[1]), m[2]]))
const samples = Object.entries(noteSamples())

describe('the preview’s messages are the core’s', () => {
  it('reads the core’s table (so that the rest of this file means something)', () => {
    expect(names('Kind').length).toBeGreaterThan(8)
    expect(names('Icon').length).toBeGreaterThan(5)
    expect(labels.size).toBe(names('Does').length)
  })
  it('there is one of every kind', () => {
    expect(new Set(samples.map(([, m]) => m.kind))).toEqual(new Set(names('Kind')))
  })
  it('every key says what it says there, and every icon exists', () => {
    for (const [name, m] of samples) {
      expect(names('Icon'), name).toContain(m.icon)
      for (const k of m.keys) expect(k.label, `${name}: ${k.does}`).toBe(labels.get(k.does))
    }
  })
  it('the fixed part of every title is one of the core’s own', () => {
    const own = samples.map(([, m]) => m.title.words.replace(/\d+/g, '{}').replace(/^\{\} (photos|files) (arrived|sent)$/, '{count} {} {word}').replace(/^\{\} of \{\} (arrived|sent)$/, '{} of {} {word}'))
    const there = (words: string) => code.includes(`"${words}"`) || code.replace(/\{\w*\}/g, '{}').includes(words.replace(/\{\w*\}/g, '{}'))
    expect(own.filter((w) => !there(w))).toEqual([])
  })
  it('two keys at most, one of them the main one at most: it comes last', () => {
    for (const [name, m] of samples) {
      expect(m.keys.length, name).toBeLessThanOrEqual(2)
      expect(m.keys.slice(0, -1).some((k) => k.main), name).toBe(false)
    }
  })
})
