/* Mission 11 §4.3: the file page and the folder have an edge of one true pixel at whatever size
   they're drawn. scripts/drawn-edges.mjs looks at the pixels; this holds how they're made, so it
   can't slip away unseen: a line drawn along with its shape gets thinner with it, and a 1080p
   monitor can't show less than a pixel. */
import { readFileSync } from 'node:fs'
import { renderToStaticMarkup } from 'react-dom/server'
import { describe, expect, it } from 'vitest'
import { FolderArt } from '../FolderArt/FolderArt'
import { FileArt } from './FileArt'

const DRAWINGS = [
  { name: 'the page', html: renderToStaticMarkup(<FileArt />), pieces: 2 },
  { name: 'the folder', html: renderToStaticMarkup(<FolderArt />), pieces: 2 },
]
const attr = (tag: string, name: string) => tag.match(new RegExp(` ${name}="([^"]*)"`))?.[1]

describe.each(DRAWINGS)('$name', ({ html, pieces }) => {
  const lines = (html.match(/<(?:path|rect|line|circle)[^>]*>/g) ?? []).filter((t) => attr(t, 'stroke') && attr(t, 'stroke') !== 'none')

  it('has an edge on every piece: two pixels on the outline, whatever its size, and the outer one cut off', () => {
    expect(lines).toHaveLength(pieces)
    for (const line of lines) {
      expect(attr(line, 'vector-effect')).toBe('non-scaling-stroke')
      expect(attr(line, 'stroke-width')).toBe('2')
      // What cuts it off is the piece's own outline, so exactly the inner pixel is left
      const id = attr(line, 'clip-path')?.match(/^url\(#(.+)\)$/)?.[1]
      const cut = html.match(new RegExp(`<clipPath id="${id}"><path d="([^"]*)"`))?.[1]
      expect(cut).toBe(attr(line, 'd'))
    }
  })

  it('says nothing to a screen reader: the file’s name and type are said in words', () => {
    expect(html).toMatch(/^<svg[^>]* aria-hidden="true"/)
    expect(html).not.toContain('<title')
  })
})

describe('several drawings on one screen', () => {
  it('don’t share a name for their gradient or outline: a list is full of them', () => {
    const html = renderToStaticMarkup(
      <>
        <FileArt />
        <FileArt />
        <FolderArt />
        <FolderArt />
      </>,
    )
    const ids = [...html.matchAll(/ id="([^"]+)"/g)].map((m) => m[1])
    expect(ids.length).toBeGreaterThan(8)
    expect(new Set(ids).size).toBe(ids.length)
    for (const [, id] of html.matchAll(/url\(#([^)]+)\)/g)) expect(ids).toContain(id)
  })
})

describe('the sizes they’re drawn at', () => {
  const css = readFileSync('src/styles/tokens.css', 'utf8')
  const px = (name: string) => Number(css.match(new RegExp(`--${name}: ([\\d.]+)px;`))?.[1])

  it('the folder: once, one and a half times or twice its drawing, so each of its lines is on a whole pixel', () => {
    const [, w, h] = DRAWINGS[1].html.match(/viewBox="0 0 (\d+) (\d+)"/)!.map(Number)
    const times = ['ready-folder', 'success-folder', 'success-folder'].map((n, i) => [px(`${n}-w${['', '', '-small'][i]}`) / w, px(`${n}-h${['', '', '-small'][i]}`) / h])
    times.push([px('success-folder-w-smallest') / w, px('success-folder-h-smallest') / h])
    expect(times).toEqual([[1, 1], [2, 2], [1.5, 1.5], [1, 1]])
  })

  it('what’s stacked behind a page has the page’s own corner, at each of its sizes', () => {
    const [, corner] = DRAWINGS[0].html.match(/<path d="M(\d+) 0H/)!.map(Number)
    for (const size of ['', '-small', '-smallest']) expect(px(`radius-doc${size}`), `radius-doc${size}`).toBeCloseTo((px(`success-card-w${size}`) * corner) / 96, 0)
  })

  it('the page in the send list: whole pixels at Windows’ 125, 150 and 175 % too', () => {
    for (const scale of [1, 1.25, 1.5, 1.75, 2]) for (const side of ['w', 'h']) expect(px(`ready-page-${side}`) * scale, `${side} at ${scale * 100} %`).toBe(Math.round(px(`ready-page-${side}`) * scale))
  })
})
