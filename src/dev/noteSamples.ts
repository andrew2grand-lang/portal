/* Every message of the core (`crates/portal-core/src/news.rs`), for the preview: `&note=not_shared`.
   Its words are the core's, not this file's: noteSamples.test.ts reads them there. */
import type { CoreDoes, CoreMessage, CoreNewsIcon, CoreNewsKind } from '../core/bridge'

const LABELS: Record<CoreDoes, string> = {
  send_anyway: 'Send anyway',
  put_on_shelf: 'Put on Shelf',
  send_as_file: 'Send as file',
  send_clipboard: 'Send it now',
  copy: 'Copy',
  show: 'Show',
  leave_them: 'Leave them',
  one_folder: 'One folder',
  decline: 'Decline',
  accept: 'Accept',
  ignore: 'Ignore',
  open: 'Open',
}

/** `keys`: what each does, the main one with a `*` */
function message(kind: CoreNewsKind, icon: CoreNewsIcon, title: string | [name: string, words: string], line: string, keys: (CoreDoes | `${CoreDoes}*`)[], stays: number | null, close = false): CoreMessage {
  return {
    kind,
    icon,
    title: typeof title === 'string' ? { words: title } : { name: title[0], words: title[1] },
    line,
    keys: keys.map((k) => {
      const does = k.replace('*', '') as CoreDoes
      return { does, label: LABELS[does], main: k.endsWith('*') }
    }),
    close,
    stays,
  }
}

/** By kind; where one kind has more than one shape, `kind-…` */
export function noteSamples(peer = 'Desk PC', app = 'Tor Browser') {
  return {
    not_shared: message('not_shared', 'lock', 'Not shared', `${app} marks copies as private`, ['send_anyway'], 5000, true),
    'not_shared-unknown': message('not_shared', 'lock', 'Not shared', 'That app marks copies as private', ['send_anyway'], 5000, true),
    'not_shared-password': message('not_shared', 'lock', 'Not shared', 'It may be a password from Google Chrome', ['send_anyway'], 5000, true),
    clipboard_sent: message('clipboard_sent', 'ok', 'Clipboard sent', `To ${peer}`, [], 2500),
    'clipboard_sent-files': message('clipboard_sent', 'file', 'Sending 3 files', `To ${peer} and Studio iMac`, [], 2500),
    'clipboard_sent-shelf': message('clipboard_sent', 'ok', 'On the Shelf', 'Your other computers have it there too', [], 2500),
    clipboard_not_sent: message('clipboard_not_sent', 'warn', 'Clipboard not sent', `${peer} isn’t connected right now`, ['put_on_shelf'], 8000, true),
    'clipboard_not_sent-private': message('clipboard_not_sent', 'warn', 'Clipboard not sent', `${app} marks copies as private`, ['send_anyway'], 8000, true),
    arrived: message('arrived', 'photo', '3 photos arrived', `From ${peer} · in Downloads`, ['copy', 'show*'], 8000),
    'arrived-one': message('arrived', 'file', ['The_Big_Kitchen_Renovation_Estimate_and_Quote_2027.pdf', 'arrived'], `From ${peer} · in Downloads`, ['copy', 'show*'], 8000),
    'arrived-many': message('arrived', 'file', '427 files arrived', 'Keep them together in one folder?', ['leave_them', 'one_folder*'], 20_000),
    sent: message('sent', 'ok', ['3gb.bin', 'sent'], `To ${peer}`, [], 5000),
    'sent-part': message('sent', 'warn', '25 of 27 sent', '2 didn’t go: IMG_2042.heic and 1 more', ['open'], 8000, true),
    wants_to_send: message('wants_to_send', 'laptop', ['Anna’s laptop', 'wants to send'], '3 files, 24 MB', ['decline', 'accept*'], null),
    wants_to_pair: message('wants_to_pair', 'laptop', ['Anna’s laptop', 'wants to pair'], 'Open Ithmo to show the code', ['ignore', 'open*'], null),
    stopped: message('stopped', 'warn', 'Transfer stopped', `${peer} ran out of space`, ['open'], 8000, true),
    not_synced: message('not_synced', 'warn', 'Not synced', 'Too big for the clipboard', ['send_as_file'], 8000, true),
    'not_synced-busy': message('not_synced', 'warn', 'Not synced', 'Couldn’t read that copy', ['send_clipboard'], 8000, true),
    shelf_full: message('shelf_full', 'warn', 'Shelf full', `Items from ${peer} weren’t kept`, ['open'], 8000, true),
    pairing_locked: message('pairing_locked', 'warn', 'Pairing is locked', 'Too many wrong codes, the last from 192.168.1.31', ['open'], 8000, true),
    not_done: message('not_done', 'warn', 'Not copied', 'It isn’t in Downloads any more', ['open'], 8000, true),
    // The longest it can be: names of thirty letters and more
    longest: message('wants_to_send', 'desktop', ['DESKTOP-4F7K2Q_Marketing_Department_2nd_Floor', 'wants to send'], 'The_Big_Kitchen_Renovation_Estimate_and_Quote_2027.pdf and 426 more, 611 MB', ['decline', 'accept*'], null),
  } satisfies Record<CoreNewsKind | `${CoreNewsKind}-${string}` | 'longest', CoreMessage>
}
export type NoteSample = keyof ReturnType<typeof noteSamples>
