/* A keycap's own promises, drawn as the window would first draw it */
import { readFileSync } from 'node:fs'
import { MotionConfig } from 'motion/react'
import { renderToStaticMarkup } from 'react-dom/server'
import { describe, expect, it } from 'vitest'
import { Key } from './Key'

const attrs = (html: string) => /<button([^>]*)>/.exec(html)![1]
const css = readFileSync('src/components/Key/Key.module.css', 'utf8')
/** What a rule says, comments aside */
const rule = (selector: string, from = css) => from.replace(/\/\*.*?\*\//gs, '').split('}').find((r) => r.split('{')[0].split(',').some((s) => s.trim() === selector))?.split('{')[1]

describe('a key', () => {
  it('is on Tab\u2019s way with reduced motion too (Motion gives it a place there only when it moves)', () => {
    for (const reducedMotion of ['never', 'always'] as const)
      expect(attrs(renderToStaticMarkup(<MotionConfig reducedMotion={reducedMotion}><Key>Save</Key></MotionConfig>)), reducedMotion).toMatch(/tabindex="0"/i)
  })
  it('\u2026and where its screen takes it off that way, it stays off', () => {
    expect(attrs(renderToStaticMarkup(<Key tabIndex={-1}>Save</Key>))).toMatch(/tabindex="-1"/i)
  })
  it('that can\u2019t be pressed casts no shadow: Motion writes the shadow\u2019s own opacity on it, so that alone doesn\u2019t hide it', () => {
    expect(renderToStaticMarkup(<Key disabled>Save</Key>)).toMatch(/style="opacity:1"/)
    expect(rule('.key:disabled .drop')).toMatch(/visibility: hidden/)
  })
})
