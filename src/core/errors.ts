/* What went wrong, for the window and for Details. The core answers a refusal with a sentence for
   the person ("“plan.pdf” still isn’t there."); a command that fails for a technical reason says so
   in its own words ("invalid args …", "No such file or directory (os error 2)"), which belong in
   Details. */

export const errText = (e: unknown): string => (e instanceof Error ? e.message : typeof e === 'string' ? e : JSON.stringify(e))

/** The core's own sentence, if it is one */
export function forPerson(e: unknown): string | undefined {
  const text = errText(e)?.trim() ?? ''
  const sentence = /^(?:[“‘\p{Lu}\d]|macOS ).*[.!?]$/su.test(text)
  return sentence && !/\bos error\b|\binvalid args\b|Error\b/.test(text) ? text : undefined
}
