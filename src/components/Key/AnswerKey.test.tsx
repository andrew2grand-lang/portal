import { renderToStaticMarkup } from 'react-dom/server'
import { expect, it } from 'vitest'
import { AnswerKey } from './AnswerKey'

const key = (done: boolean) =>
  renderToStaticMarkup(
    <AnswerKey done={done} said="Copied" icon={<svg data-was="copy" />}>
      Copy
    </AnswerKey>,
  )

/** What a screen reader hears as the key's name: its words without the hidden ones */
const name = (html: string) =>
  html
    .slice(html.indexOf('<button'), html.indexOf('</button>'))
    .replace(/<span aria-hidden="true">[^<]*<\/span>/g, '')
    .replace(/<[^>]*>/g, '')

it('lays both words out, so the key keeps its width, and names itself by one', () => {
  for (const done of [false, true]) {
    expect(key(done)).toContain('Copy')
    expect(key(done)).toContain('Copied')
  }
  expect(name(key(false))).toBe('Copy')
  expect(name(key(true))).toBe('Copied')
})

it('shows a tick instead of its own icon while it says what it did', () => {
  expect(key(false)).toContain('data-was="copy"')
  expect(key(true)).not.toContain('data-was="copy"')
})

it('says it once to a screen reader, and has nothing to say before', () => {
  const said = (html: string) => /role="status"[^>]*>([^<]*)</.exec(html)?.[1]
  expect(said(key(false))).toBe('')
  expect(said(key(true))).toBe('Copied')
})
