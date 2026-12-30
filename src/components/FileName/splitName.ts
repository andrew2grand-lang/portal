/** A name's letters as a person counts them: an accent or an emoji of several parts is one */
export function letters(name: string): string[] {
  // (nearly every name: with the letters of an English keyboard only, one is one. A grid of files asks for all it shows)
  if (/^[\x20-\x7e]*$/.test(name)) return [...name]
  if (typeof Intl !== 'undefined' && 'Segmenter' in Intl) return [...new Intl.Segmenter(undefined, { granularity: 'grapheme' }).segment(name)].map((x) => x.segment)
  return [...name]
}

/** A type longer than this is no type ("Minutes of 3.November, final") */
const LONGEST_TYPE = 8

/** [what can be shortened, what always stays]: the type and `before` letters
    in front of it, at most half of the name. It never begins with a space: after the dots that's a hole */
export function splitName(name: string, before = 5): [string, string] {
  const all = letters(name)
  const dot = all.lastIndexOf('.')
  const type = dot > 0 && all.length - dot <= LONGEST_TYPE ? all.length - dot : 0
  let at = all.length - Math.min(Math.floor(all.length / 2), type + before)
  while (at < all.length - 1 && !all[at].trim()) at++
  return [all.slice(0, at).join(''), all.slice(at).join('')]
}

/** The same inside a sentence: at most `most` letters of it, its end always there */
export function shortName(name: string, most = 56): string {
  const all = letters(name)
  if (all.length <= most) return name
  const [, end] = splitName(name, 9)
  return `${all.slice(0, most - letters(end).length - 1).join('')}…${end}`
}
