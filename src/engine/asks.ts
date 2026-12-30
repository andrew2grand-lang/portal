/* What a transfer that can't go on by itself asks (Mission 11 §2.7), in words.
   Everything else goes on by itself, so these are rare: what's left to send is
   gone, it changed while Ithmo was closed, the folder files are saved in isn't
   there (its drive was pulled out), or Ithmo closed unexpectedly twice in a row
   at the same place. */
import { APP_NAME } from '../platform'
import { cloudName } from './clouds'
import { plural } from './format'
import type { Asks } from './types'

export interface AskWords {
  /** What happened, in one sentence */
  line: string
  /** What happens next (empty: the key says it) */
  next: string
  /** The key that answers it, beside Cancel */
  key: 'Resume' | 'Send again' | 'Try again'
}

/** `self`: "this Mac" or "this PC" */
export function askWords(asks: Asks, self: string): AskWords {
  switch (asks.why) {
    case 'twice':
      return { line: `${APP_NAME} closed unexpectedly twice at this point, so it waits for you.`, next: '', key: 'Resume' }
    case 'gone': {
      const many = asks.more > 0
      return {
        line: `“${asks.name}”${many ? ` and ${asks.more} more aren’t` : ' isn’t'} on ${self} any more.`,
        // (Send again looks for it once more: beside "by itself" alone nobody knew what the key is for)
        next: `Once ${many ? 'they’re' : 'it’s'} back it goes on, by itself or with Send again.`,
        key: 'Send again',
      }
    }
    case 'changed':
      return { line: `“${asks.name}” changed while ${APP_NAME} was closed.`, next: 'Send again sends it as it is now.', key: 'Send again' }
    // (its own screen says more: CloudStep.tsx)
    case 'cloud':
      return { line: `${plural(asks.files, 'file')} didn’t come from ${cloudName[asks.place]}.`, next: 'Try again, or send the rest.', key: 'Try again' }
    case 'away':
      return { line: `The folder “${asks.name}” isn’t there, so nothing can be saved.`, next: 'Once it’s back it goes on, by itself or with Resume.', key: 'Resume' }
  }
}
